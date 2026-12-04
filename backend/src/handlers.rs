use crate::middleware::AuthUser;
use crate::RedisCache;
use axum::{
    debug_handler,
    extract::{Extension, Json, Path},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::{DateTime, Utc};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, Row};
use std::sync::Arc;

#[derive(Serialize, Deserialize)]
pub struct Todo {
    pub id: i32,
    pub title: String,
    pub completed: bool,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreateTodo {
    pub title: String,
}

#[debug_handler]
pub async fn list_todos(
    AuthUser { user_id, .. }: AuthUser,
    Extension(pool): Extension<Arc<PgPool>>,
    Extension(cache): Extension<RedisCache>,
) -> impl IntoResponse {
    let cache_key = format!("todos_cache_user_{}", user_id);
    if let Some(client) = &cache.0 {
        match client.get_multiplexed_async_connection().await {
            Ok(mut connection) => match connection.get::<_, Option<String>>(&cache_key).await {
                Ok(Some(cached)) => match serde_json::from_str::<Vec<Todo>>(&cached) {
                    Ok(todos) => return (StatusCode::OK, axum::Json(todos)).into_response(),
                    Err(error) => tracing::warn!("Ignoring invalid cached todo response: {error}"),
                },
                Ok(None) => {}
                Err(error) => tracing::warn!("Redis cache read failed: {error}"),
            },
            Err(error) => tracing::warn!("Redis connection failed: {error}"),
        }
    }

    let rows = match sqlx::query(
        r#"SELECT id, title, completed, created_at
           FROM todos
           WHERE owner_id = $1
           ORDER BY id"#,
    )
    .bind(user_id)
    .fetch_all(&*pool)
    .await
    {
        Ok(rows) => rows,
        Err(error) => {
            tracing::error!("Failed to list todos: {error}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let todos: Vec<Todo> = rows
        .into_iter()
        .map(|row| Todo {
            id: row.get("id"),
            title: row.get("title"),
            completed: row.get("completed"),
            created_at: row.get::<Option<DateTime<Utc>>, _>("created_at"),
        })
        .collect();

    if let Some(client) = &cache.0 {
        match serde_json::to_string(&todos) {
            Ok(serialized) => match client.get_multiplexed_async_connection().await {
                Ok(mut connection) => {
                    if let Err(error) = connection
                        .set_ex::<_, _, ()>(&cache_key, serialized, 30)
                        .await
                    {
                        tracing::warn!("Redis cache write failed: {error}");
                    }
                }
                Err(error) => tracing::warn!("Redis connection failed: {error}"),
            },
            Err(error) => tracing::warn!("Failed to serialize todo cache: {error}"),
        }
    }

    (StatusCode::OK, axum::Json(todos)).into_response()
}

pub async fn create_todo(
    AuthUser { user_id, .. }: AuthUser,
    Extension(pool): Extension<Arc<PgPool>>,
    Extension(cache): Extension<RedisCache>,
    Json(payload): Json<CreateTodo>,
) -> impl IntoResponse {
    let title = payload.title.trim();
    if title.is_empty() || title.len() > 500 {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({"error":"title must be 1-500 characters"})),
        )
            .into_response();
    }

    let rec = sqlx::query(
        "INSERT INTO todos (title, owner_id) VALUES ($1, $2) RETURNING id, title, completed, created_at"
    )
    .bind(title)
    .bind(user_id)
    .fetch_one(&*pool)
    .await;
    let rec = match rec {
        Ok(rec) => rec,
        Err(error) => {
            tracing::error!("Failed to create todo: {error}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    invalidate_todo_cache(&cache, user_id).await;

    let todo = Todo {
        id: rec.get("id"),
        title: rec.get("title"),
        completed: rec.get("completed"),
        created_at: rec.get("created_at"),
    };
    (StatusCode::CREATED, axum::Json(json!(todo))).into_response()
}

pub async fn toggle_todo(
    AuthUser { user_id, .. }: AuthUser,
    Extension(pool): Extension<Arc<PgPool>>,
    Extension(cache): Extension<RedisCache>,
    Path(id): Path<i32>,
) -> impl IntoResponse {
    let rec = sqlx::query(
        r#"UPDATE todos
           SET completed = NOT completed
           WHERE id = $1 AND owner_id = $2
           RETURNING id, title, completed, created_at"#,
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&*pool)
    .await;

    match rec {
        Ok(Some(r)) => {
            invalidate_todo_cache(&cache, user_id).await;

            let todo = Todo {
                id: r.get("id"),
                title: r.get("title"),
                completed: r.get("completed"),
                created_at: r.get("created_at"),
            };
            (StatusCode::OK, Json(json!(todo)))
        }
        _ => (
            StatusCode::NOT_FOUND,
            Json(json!({"error":"not found or not owned"})),
        ),
    }
}

async fn invalidate_todo_cache(cache: &RedisCache, user_id: i32) {
    let Some(client) = &cache.0 else {
        return;
    };
    let mut connection = match client.get_multiplexed_async_connection().await {
        Ok(connection) => connection,
        Err(error) => {
            tracing::warn!("Redis connection failed while invalidating cache: {error}");
            return;
        }
    };
    if let Err(error) = connection
        .del::<_, ()>(format!("todos_cache_user_{user_id}"))
        .await
    {
        tracing::warn!("Redis cache invalidation failed: {error}");
    }
}
