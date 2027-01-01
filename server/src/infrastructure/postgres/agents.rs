use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{
        ACTOR_ID, AGENT_RUNTIME_ID, CONFIG, CREATED_AT, DESCRIPTION, ENABLED, ID, NAME,
        ORGANIZATION_ID, USER_ID,
    },
    tables::{AGENTS, ORGANIZATION_USERS},
};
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
    let sql = format!(
        "INSERT INTO {AGENTS} \
         ({ID}, {ORGANIZATION_ID}, {ACTOR_ID}, {NAME}, {DESCRIPTION}, {AGENT_RUNTIME_ID}, {CONFIG}, {ENABLED}) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *"
    );
    sqlx::query_as::<_, Agent>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(organization_id)
        .bind(actor_id)
        .bind(&request.name)
        .bind(&request.description)
        .bind(request.agent_runtime_id)
        .bind(config)
        .bind(request.enabled)
        .fetch_one(executor)
        .await
}

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<Option<Agent>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("SELECT * FROM {AGENTS} WHERE {ID} = $1");
    sqlx::query_as::<_, Agent>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub async fn list_for_user<'e, E>(executor: E, user_id: Uuid) -> Result<Vec<Agent>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT DISTINCT a.* FROM {AGENTS} AS a \
         JOIN {ORGANIZATION_USERS} AS ou ON ou.{ORGANIZATION_ID} = a.{ORGANIZATION_ID} \
         WHERE ou.{USER_ID} = $1 ORDER BY a.{CREATED_AT}, a.{ID}"
    );
    sqlx::query_as::<_, Agent>(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_all(executor)
        .await
}
