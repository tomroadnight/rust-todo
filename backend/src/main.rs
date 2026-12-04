use anyhow::Context;
use axum::serve;
use my_rust_todo::{
    appauth::{initialize_password_auth, validate_jwt_secret},
    db::create_pool,
};
use std::{net::SocketAddr, sync::Arc};
use tracing_subscriber::FmtSubscriber;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(tracing::Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    validate_jwt_secret()?;
    initialize_password_auth()?;
    let pool = Arc::new(create_pool().await?);
    let app = my_rust_todo::app(pool)?;

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind API listener to {addr}"))?;
    serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
