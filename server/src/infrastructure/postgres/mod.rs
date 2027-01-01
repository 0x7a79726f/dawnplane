pub mod actors;
pub mod agent_runs;
pub mod agent_runtimes;
pub mod agent_sessions;
pub mod agents;
pub mod credentials;
pub mod organization_users;
pub mod organizations;
pub mod projects;
pub mod refresh_tokens;
pub mod schema;
pub mod tasks;
pub mod users;

use anyhow::Context;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

pub async fn connect(database_url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
        .context("failed to connect to PostgreSQL")?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("failed to run database migrations")?;
    Ok(pool)
}
