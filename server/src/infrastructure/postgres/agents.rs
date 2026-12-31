use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{Agent, AgentCreatable};

pub async fn create<'e, E>(
    executor: E,
    id: Uuid,
    organization_id: Uuid,
    actor_id: Uuid,
    request: &AgentCreatable,
    config: &Value,
) -> Result<Agent, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, Agent>(
        "INSERT INTO dawnplane_agents \
         (id, organization_id, actor_id, name, description, runtime, config, enabled) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *",
    )
    .bind(id)
    .bind(organization_id)
    .bind(actor_id)
    .bind(&request.name)
    .bind(&request.description)
    .bind(&request.runtime)
    .bind(config)
    .bind(request.enabled)
    .fetch_one(executor)
    .await
}

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<Option<Agent>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, Agent>("SELECT * FROM dawnplane_agents WHERE id = $1")
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub async fn list<'e, E>(executor: E) -> Result<Vec<Agent>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, Agent>("SELECT * FROM dawnplane_agents ORDER BY created_at, id")
        .fetch_all(executor)
        .await
}
