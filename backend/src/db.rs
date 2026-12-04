use crate::config;
use anyhow::{Context, Result};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::time::Duration;

pub async fn create_pool() -> Result<PgPool> {
    let db_url = match config::optional("DATABASE_URL")? {
        Some(url) if !url.is_empty() => url,
        Some(_) => anyhow::bail!("DATABASE_URL must not be empty"),
        None => config::required("DATABASE_URL_TEST")
            .context("DATABASE_URL or DATABASE_URL_FILE must be set")?,
    };

    let pool = loop {
        match PgPoolOptions::new()
            .max_connections(5)
            .connect(&db_url)
            .await
        {
            Ok(pool) => break pool,
            Err(error) => {
                tracing::warn!("Waiting for Postgres: {error}");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    };

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("failed to run database migrations")?;

    Ok(pool)
}
