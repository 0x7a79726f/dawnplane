use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use dawnplane::application::{ApplicationConfiguration, ApplicationState, AuthenticationService};
use dawnplane::infrastructure::{apalis, memcached, postgres};
use dawnplane::routes;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    load_environment();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "dawnplane=info".into()),
        )
        .init();
    let config = ApplicationConfiguration::from_env()?;
    let pool = postgres::connect(&config.database_url).await?;
    let cache = Arc::new(memcached::connect(&config.memcached_url).await?);
    apalis::initialize(&pool)
        .await
        .context("failed to run Apalis migrations")?;
    let listener = TcpListener::bind(config.bind_address)
        .await
        .with_context(|| format!("failed to bind {}", config.bind_address))?;
    tracing::info!(addr = %config.bind_address, "dawnplane listening");
    let state = ApplicationState::new(
        pool,
        AuthenticationService::new(&config.jwt_secret)
            .context("invalid authentication configuration")?,
        cache,
    );
    let worker = apalis::spawn_agent_worker(state.clone());
    let result = axum::serve(
        listener,
        routes::router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await;
    worker.stop().await;
    result.context("server error")?;
    Ok(())
}

fn load_environment() {
    #[cfg(debug_assertions)]
    dotenvy::from_filename(".env.development").ok();
    dotenvy::dotenv().ok();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
