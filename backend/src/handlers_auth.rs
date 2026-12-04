use crate::appauth::{
    create_jwt, dummy_password_hash, hash_password, validate_password, verify_password,
    MAX_PASSWORD_BYTES,
};
use crate::middleware::AuthUser;
use crate::models::{AuthResponse, LoginPayload, RegisterPayload, UserPublic};
use crate::RedisCache;
use axum::{extract::Extension, http::StatusCode, Json};
use chrono::Utc;
use redis::AsyncCommands;
use serde_json::json;
use sqlx::{PgPool, Row};
use std::sync::Arc;

pub async fn register(
    Extension(pool): Extension<Arc<PgPool>>,
    Json(payload): Json<RegisterPayload>,
) -> Result<(StatusCode, Json<AuthResponse>), (StatusCode, Json<serde_json::Value>)> {
    let email = payload.email.trim().to_ascii_lowercase();
    if email.len() > 254
        || !email.contains('@')
        || email.starts_with('@')
        || email.ends_with('@')
        || email.chars().any(char::is_whitespace)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"invalid email"})),
        ));
    }
    if let Err(error) = validate_password(&payload.password) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"error": error.to_string()})),
        ));
    }

    let password_hash = hash_password(&payload.password).map_err(|error| {
        tracing::error!("Failed to hash password during registration: {error}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error":"registration failed"})),
        )
    })?;
    let rec =
        sqlx::query("INSERT INTO users (email, password_hash) VALUES ($1, $2) RETURNING id, email")
            .bind(&email)
            .bind(&password_hash)
            .fetch_one(&*pool)
            .await
            .map_err(|error| {
                if error
                    .as_database_error()
                    .is_some_and(|database_error| database_error.is_unique_violation())
                {
                    return (
                        StatusCode::CONFLICT,
                        Json(json!({"error":"email is already registered"})),
                    );
                }

                tracing::error!("Failed to register user: {error}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({"error":"registration failed"})),
                )
            })?;

    let token = create_jwt(rec.get("id")).map_err(|error| {
        tracing::error!("Failed to issue JWT after registration: {error}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error":"registration failed"})),
        )
    })?;
    let user = UserPublic {
        id: rec.get("id"),
        email: rec.get("email"),
    };
    Ok((StatusCode::CREATED, Json(AuthResponse { token, user })))
}

pub async fn login(
    Extension(pool): Extension<Arc<PgPool>>,
    Json(payload): Json<LoginPayload>,
) -> Result<(StatusCode, Json<AuthResponse>), (StatusCode, Json<serde_json::Value>)> {
    if payload.password.len() > MAX_PASSWORD_BYTES {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"password must not exceed 1024 bytes"})),
        ));
    }

    let email = payload.email.trim().to_ascii_lowercase();
    let rec = sqlx::query("SELECT id, email, password_hash FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&*pool)
        .await
        .map_err(|error| {
            tracing::error!("Failed to look up user during login: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error":"login failed"})),
            )
        })?;

    let rec = match rec {
        Some(r) => r,
        None => {
            let dummy_hash = dummy_password_hash().map_err(|error| {
                tracing::error!("Failed to initialize dummy password hash: {error}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({"error":"login failed"})),
                )
            })?;
            verify_password(dummy_hash, &payload.password);
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({"error":"invalid credentials"})),
            ));
        }
    };
    let password_hash: String = rec.get("password_hash");
    if !verify_password(&password_hash, &payload.password) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":"invalid credentials"})),
        ));
    }

    let token = create_jwt(rec.get("id")).map_err(|error| {
        tracing::error!("Failed to issue JWT after login: {error}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error":"login failed"})),
        )
    })?;
    let user = UserPublic {
        id: rec.get("id"),
        email: rec.get("email"),
    };
    Ok((StatusCode::OK, Json(AuthResponse { token, user })))
}

pub async fn logout(
    AuthUser {
        jti, expires_at, ..
    }: AuthUser,
    Extension(cache): Extension<RedisCache>,
) -> StatusCode {
    let Some(client) = cache.0 else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };
    let mut connection = match client.get_multiplexed_async_connection().await {
        Ok(connection) => connection,
        Err(error) => {
            tracing::error!("Redis unavailable during logout: {error}");
            return StatusCode::SERVICE_UNAVAILABLE;
        }
    };
    let ttl = expires_at.saturating_sub(Utc::now().timestamp()).max(1) as u64;
    match connection
        .set_ex::<_, _, ()>(format!("revoked_jwt:{jti}"), "1", ttl)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(error) => {
            tracing::error!("Failed to revoke JWT: {error}");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}
