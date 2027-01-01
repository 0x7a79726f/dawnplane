use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::schema::{
    columns::{
        AGENT_ID, ID, LAST_ACTIVE_AT, LOCATION, ORGANIZATION_ID, RUNTIME_SESSION_ID, STATUS,
        TASK_ID,
    },
    tables::AGENT_SESSIONS,
};
use crate::models::{AgentSession, SessionStatus};

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<AgentSession, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("SELECT * FROM {AGENT_SESSIONS} WHERE {ID} = $1");
    sqlx::query_as::<_, AgentSession>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_one(executor)
        .await
}

pub async fn get_or_create(
    connection: &mut PgConnection,
    id: Uuid,
    organization_id: Uuid,
    task_id: Uuid,
    agent_id: Uuid,
    location: &str,
) -> Result<AgentSession, sqlx::Error> {
    let sql = format!(
        "INSERT INTO {AGENT_SESSIONS} \
         ({ID}, {ORGANIZATION_ID}, {TASK_ID}, {AGENT_ID}, {STATUS}, {LOCATION}) \
         VALUES ($1, $2, $3, $4, $5, $6) \
         ON CONFLICT ({TASK_ID}, {AGENT_ID}, {LOCATION}) DO NOTHING \
         RETURNING *"
    );
    let inserted = sqlx::query_as::<_, AgentSession>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(organization_id)
        .bind(task_id)
        .bind(agent_id)
        .bind(SessionStatus::Idle)
        .bind(location)
        .fetch_optional(&mut *connection)
        .await?;
    if let Some(session) = inserted {
        return Ok(session);
    }
    // A new statement sees the winner's commit after ON CONFLICT waited for it.
    let sql = format!(
        "SELECT * FROM {AGENT_SESSIONS} \
         WHERE {TASK_ID} = $1 AND {AGENT_ID} = $2 AND {LOCATION} = $3"
    );
    sqlx::query_as::<_, AgentSession>(sqlx::AssertSqlSafe(sql))
        .bind(task_id)
        .bind(agent_id)
        .bind(location)
        .fetch_one(connection)
        .await
}

pub async fn set_runtime_session_id<'e, E>(
    executor: E,
    id: Uuid,
    runtime_session_id: &str,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "UPDATE {AGENT_SESSIONS} \
         SET {RUNTIME_SESSION_ID} = $2, {LAST_ACTIVE_AT} = now() WHERE {ID} = $1"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(runtime_session_id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn set_status<'e, E>(
    executor: E,
    id: Uuid,
    status: SessionStatus,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "UPDATE {AGENT_SESSIONS} \
         SET {STATUS} = $2, {LAST_ACTIVE_AT} = now() WHERE {ID} = $1"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(status)
        .execute(executor)
        .await?;
    Ok(())
}
