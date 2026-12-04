use crate::{appauth::decode_jwt, RedisCache};
use axum::{
    body::Body,
    extract::{ConnectInfo, FromRequestParts, Request, State},
    http::{header, request::Parts, HeaderName, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use redis::AsyncCommands;
use std::{
    collections::HashMap,
    future::Future,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub struct AuthUser {
    pub user_id: i32,
    pub jti: String,
    pub expires_at: i64,
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    fn from_request_parts(
        parts: &mut Parts,
        _state: &S,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        async move {
            let auth = parts
                .headers
                .get(header::AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .ok_or(StatusCode::UNAUTHORIZED)?;
            let token = auth
                .strip_prefix("Bearer ")
                .ok_or(StatusCode::UNAUTHORIZED)?;
            let claims = decode_jwt(token).map_err(|_| StatusCode::UNAUTHORIZED)?;
            let redis_client = parts
                .extensions
                .get::<RedisCache>()
                .and_then(|cache| cache.0.clone());

            if let Some(client) = redis_client {
                let mut connection =
                    client
                        .get_multiplexed_async_connection()
                        .await
                        .map_err(|error| {
                            tracing::error!("Redis unavailable during token validation: {error}");
                            StatusCode::SERVICE_UNAVAILABLE
                        })?;
                let revoked = connection
                    .get::<_, Option<String>>(format!("revoked_jwt:{}", claims.jti))
                    .await
                    .map_err(|error| {
                        tracing::error!("Redis token revocation check failed: {error}");
                        StatusCode::SERVICE_UNAVAILABLE
                    })?;
                if revoked.is_some() {
                    return Err(StatusCode::UNAUTHORIZED);
                }
            }

            Ok(AuthUser {
                user_id: claims.sub,
                jti: claims.jti,
                expires_at: claims.exp,
            })
        }
    }
}

const MAX_RATE_LIMIT_BUCKETS: usize = 10_000;
const GLOBAL_LIMIT: LimitPolicy = LimitPolicy {
    name: "global",
    requests: 120,
    window: Duration::from_secs(60),
};
const LOGIN_LIMIT: LimitPolicy = LimitPolicy {
    name: "login",
    requests: 10,
    window: Duration::from_secs(60),
};
const REGISTER_LIMIT: LimitPolicy = LimitPolicy {
    name: "register",
    requests: 5,
    window: Duration::from_secs(60 * 60),
};

#[derive(Clone)]
pub struct RateLimiter {
    buckets: Arc<Mutex<HashMap<(IpAddr, &'static str), RateLimitBucket>>>,
    trust_proxy_headers: bool,
}

#[derive(Clone, Copy)]
struct LimitPolicy {
    name: &'static str,
    requests: u32,
    window: Duration,
}

struct RateLimitBucket {
    started_at: Instant,
    requests: u32,
    window: Duration,
}

impl RateLimiter {
    pub fn new(trust_proxy_headers: bool) -> Self {
        Self {
            buckets: Arc::new(Mutex::new(HashMap::new())),
            trust_proxy_headers,
        }
    }

    fn check(&self, ip: IpAddr, policies: &[LimitPolicy], now: Instant) -> Result<(), u64> {
        let mut buckets = self
            .buckets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        buckets.retain(|_, bucket| now.duration_since(bucket.started_at) < bucket.window);

        for policy in policies {
            if let Some(bucket) = buckets.get(&(ip, policy.name)) {
                if bucket.requests >= policy.requests {
                    let elapsed = now.duration_since(bucket.started_at);
                    return Err(policy.window.saturating_sub(elapsed).as_secs().max(1));
                }
            }
        }

        let new_buckets = policies
            .iter()
            .filter(|policy| !buckets.contains_key(&(ip, policy.name)))
            .count();
        if buckets.len() + new_buckets > MAX_RATE_LIMIT_BUCKETS {
            return Err(60);
        }

        for policy in policies {
            let bucket = buckets.entry((ip, policy.name)).or_insert(RateLimitBucket {
                started_at: now,
                requests: 0,
                window: policy.window,
            });
            bucket.requests += 1;
        }
        Ok(())
    }
}

pub async fn rate_limit(
    State(limiter): State<RateLimiter>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let peer_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(address)| address.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let client_ip = if limiter.trust_proxy_headers {
        request
            .headers()
            .get(HeaderName::from_static("x-forwarded-for"))
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(',').last())
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(peer_ip)
    } else {
        peer_ip
    };

    let mut policies = vec![GLOBAL_LIMIT];
    match request.uri().path() {
        "/api/auth/login" => policies.push(LOGIN_LIMIT),
        "/api/auth/register" => policies.push(REGISTER_LIMIT),
        _ => {}
    }

    if let Err(retry_after) = limiter.check(client_ip, &policies, Instant::now()) {
        let mut response = (StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded").into_response();
        response.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from_str(&retry_after.to_string()).expect("numeric Retry-After value"),
        );
        return response;
    }

    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_allows_the_configured_burst_then_resets() {
        let limiter = RateLimiter::new(false);
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let policy = LimitPolicy {
            name: "test",
            requests: 2,
            window: Duration::from_secs(10),
        };
        let started_at = Instant::now();

        assert!(limiter.check(ip, &[policy], started_at).is_ok());
        assert!(limiter.check(ip, &[policy], started_at).is_ok());
        assert_eq!(limiter.check(ip, &[policy], started_at), Err(10));
        assert!(limiter
            .check(ip, &[policy], started_at + Duration::from_secs(10))
            .is_ok());
    }
}
