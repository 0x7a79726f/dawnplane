use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{CONFIG, CREATED_AT, ID, KIND, NAME, ORGANIZATION_ID, ROLE, USER_ID},
    tables::{AGENT_RUNTIMES, ORGANIZATION_USERS},
};
use crate::models::{AgentRuntime, AgentRuntimeCreatable, OrganizationRole};

pub async fn create<'e, E>(
    executor: E,
    id: Uuid,
    organization_id: Uuid,
    request: &AgentRuntimeCreatable,
    config: &Value,
) -> Result<AgentRuntime, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "INSERT INTO {AGENT_RUNTIMES} \
         ({ID}, {ORGANIZATION_ID}, {NAME}, {KIND}, {CONFIG}) \
         VALUES ($1, $2, $3, $4, $5) RETURNING *"
    );
    sqlx::query_as::<_, AgentRuntime>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(organization_id)
        .bind(&request.name)
        .bind(&request.kind)
        .bind(config)
        .fetch_one(executor)
        .await
}

pub async fn update<'e, E>(
    executor: E,
    id: Uuid,
    name: &str,
    kind: &str,
    config: &Value,
) -> Result<Option<AgentRuntime>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "UPDATE {AGENT_RUNTIMES} SET {NAME} = $2, {KIND} = $3, {CONFIG} = $4 \
         WHERE {ID} = $1 RETURNING *"
    );
    sqlx::query_as::<_, AgentRuntime>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(name)
        .bind(kind)
        .bind(config)
        .fetch_optional(executor)
        .await
}

pub async fn delete<'e, E>(executor: E, id: Uuid) -> Result<bool, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("DELETE FROM {AGENT_RUNTIMES} WHERE {ID} = $1");
    Ok(sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .execute(executor)
        .await?
        .rows_affected()
        > 0)
}

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<Option<AgentRuntime>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("SELECT * FROM {AGENT_RUNTIMES} WHERE {ID} = $1");
    sqlx::query_as::<_, AgentRuntime>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub async fn list_for_user<'e, E>(
    executor: E,
    user_id: Uuid,
) -> Result<Vec<AgentRuntime>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT r.* FROM {AGENT_RUNTIMES} AS r \
         JOIN {ORGANIZATION_USERS} AS ou ON ou.{ORGANIZATION_ID} = r.{ORGANIZATION_ID} \
         WHERE ou.{USER_ID} = $1 AND ou.{ROLE} >= $2 ORDER BY r.{CREATED_AT}, r.{ID}"
    );
    sqlx::query_as::<_, AgentRuntime>(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .bind(OrganizationRole::Admin)
        .fetch_all(executor)
        .await
}

pub async fn list_by_organization<'e, E>(
    executor: E,
    organization_id: Uuid,
) -> Result<Vec<AgentRuntime>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT * FROM {AGENT_RUNTIMES} WHERE {ORGANIZATION_ID} = $1 ORDER BY {CREATED_AT}, {ID}"
    );
    sqlx::query_as::<_, AgentRuntime>(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .fetch_all(executor)
        .await
}
