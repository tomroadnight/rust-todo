pub mod appauth;
pub mod config;
pub mod db;
pub mod handlers;
pub mod handlers_auth;
pub mod middleware;
pub mod models;

use anyhow::{bail, Context, Result};
use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderName, HeaderValue, Method},
    middleware as axum_middleware,
    routing::{get, post, put},
    Extension, Router,
};
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    set_header::SetResponseHeaderLayer,
};

#[derive(Clone)]
pub struct RedisCache(pub Option<redis::Client>);

pub fn app(pool: Arc<PgPool>) -> Result<Router> {
    let allowed_origins = match config::optional("CORS_ALLOWED_ORIGINS")? {
        Some(origins) => origins
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(|origin| parse_origin(origin, config::is_production()))
            .collect::<Result<Vec<_>>>()?,
        None if !config::is_production() => vec![
            HeaderValue::from_static("http://localhost:5173"),
            HeaderValue::from_static("http://127.0.0.1:5173"),
        ],
        None => bail!("CORS_ALLOWED_ORIGINS must be configured in production"),
    };
    if allowed_origins.is_empty() {
        bail!("CORS_ALLOWED_ORIGINS must contain at least one origin");
    }

    let redis_url = config::optional("REDIS_URL")?;
    if config::is_production() && redis_url.is_none() {
        bail!("REDIS_URL must be configured in production");
    }
    let redis_cache = RedisCache(
        redis_url
            .map(|url| redis::Client::open(url).context("invalid Redis URL"))
            .transpose()?,
    );

    let trust_proxy_headers = env_bool("TRUST_PROXY_HEADERS", false)?;
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT]);

    Ok(Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/auth/register", post(handlers_auth::register))
        .route("/api/auth/login", post(handlers_auth::login))
        .route("/api/auth/logout", post(handlers_auth::logout))
        .route(
            "/api/todos",
            get(handlers::list_todos).post(handlers::create_todo),
        )
        .route("/api/todos/{id}/toggle", put(handlers::toggle_todo))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(Extension(pool))
        .layer(Extension(redis_cache))
        .layer(cors)
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(axum_middleware::from_fn_with_state(
            middleware::RateLimiter::new(trust_proxy_headers),
            middleware::rate_limit,
        )))
}

fn env_bool(name: &str, default: bool) -> Result<bool> {
    match std::env::var(name) {
        Ok(value) if value.eq_ignore_ascii_case("true") => Ok(true),
        Ok(value) if value.eq_ignore_ascii_case("false") => Ok(false),
        Ok(_) => bail!("{name} must be either true or false"),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(error).with_context(|| format!("failed to read {name}")),
    }
}

fn parse_origin(origin: &str, production: bool) -> Result<HeaderValue> {
    let has_allowed_scheme = if production {
        origin.starts_with("https://")
    } else {
        origin.starts_with("https://") || origin.starts_with("http://")
    };
    let authority = origin
        .split_once("://")
        .map(|(_, authority)| authority)
        .unwrap_or_default();
    if !has_allowed_scheme
        || authority.is_empty()
        || authority
            .chars()
            .any(|character| matches!(character, '/' | '?' | '#' | '@'))
        || authority.chars().any(char::is_whitespace)
        || origin == "*"
    {
        bail!("invalid origin in CORS_ALLOWED_ORIGINS: {origin}");
    }

    HeaderValue::try_from(origin)
        .with_context(|| format!("invalid origin in CORS_ALLOWED_ORIGINS: {origin}"))
}

#[cfg(test)]
mod tests {
    use super::parse_origin;

    #[test]
    fn production_cors_requires_an_exact_https_origin() {
        assert!(parse_origin("https://todos.example.com", true).is_ok());
        assert!(parse_origin("http://todos.example.com", true).is_err());
        assert!(parse_origin("https://todos.example.com/path", true).is_err());
        assert!(parse_origin("*", true).is_err());
    }
}
