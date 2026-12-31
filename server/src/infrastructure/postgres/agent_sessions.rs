use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::models::{AgentSession, SessionStatus};

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<AgentSession, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, AgentSession>("SELECT * FROM dawnplane_agent_sessions WHERE id = $1")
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
    let inserted = sqlx::query_as::<_, AgentSession>(
        "INSERT INTO dawnplane_agent_sessions \
         (id, organization_id, task_id, agent_id, status, location) \
         VALUES ($1, $2, $3, $4, $5, $6) \
         ON CONFLICT (task_id, agent_id, location) DO NOTHING \
         RETURNING *",
    )
    .bind(id)
    .bind(organization_id)
    .bind(task_id)
    .bind(agent_id)
    .bind(SessionStatus::Idle.as_str())
    .bind(location)
    .fetch_optional(&mut *connection)
    .await?;
    if let Some(session) = inserted {
        return Ok(session);
    }
    // A new statement sees the winner's commit after ON CONFLICT waited for it.
    sqlx::query_as::<_, AgentSession>(
        "SELECT * FROM dawnplane_agent_sessions WHERE task_id = $1 AND agent_id = $2 AND location = $3",
    )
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
    sqlx::query(
        "UPDATE dawnplane_agent_sessions \
         SET runtime_session_id = $2, last_active_at = now() WHERE id = $1",
    )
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
    sqlx::query(
        "UPDATE dawnplane_agent_sessions \
         SET status = $2, last_active_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(status.as_str())
    .execute(executor)
    .await?;
    Ok(())
}
