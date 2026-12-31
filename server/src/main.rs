use anyhow::Context;
use dawnplane::application::{ApplicationConfiguration, ApplicationState};
use dawnplane::infrastructure::{apalis, postgres};
use dawnplane::routes;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "dawnplane=info".into()),
        )
        .init();
    let config = ApplicationConfiguration::from_env()?;
    let pool = postgres::connect(&config.database_url).await?;
    apalis::initialize(&pool)
        .await
        .context("failed to run Apalis migrations")?;
    let listener = TcpListener::bind(config.bind_address)
        .await
        .with_context(|| format!("failed to bind {}", config.bind_address))?;
    tracing::info!(addr = %config.bind_address, "dawnplane listening");
    let state = ApplicationState::new(pool);
    let worker = apalis::spawn_agent_worker(state.clone());
    let result = axum::serve(listener, routes::router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await;
    worker.stop().await;
    result.context("server error")?;
    Ok(())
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
