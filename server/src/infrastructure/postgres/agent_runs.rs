use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{AgentRun, RunStatus};

pub async fn create_queued<'e, E>(
    executor: E,
    id: Uuid,
    organization_id: Uuid,
    agent_id: Uuid,
    session_id: Uuid,
    input: &Value,
) -> Result<AgentRun, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, AgentRun>(
        "INSERT INTO dawnplane_agent_runs (id, organization_id, agent_id, session_id, status, input) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING *",
    )
    .bind(id)
    .bind(organization_id)
    .bind(agent_id)
    .bind(session_id)
    .bind(RunStatus::Queued.as_str())
    .bind(input)
    .fetch_one(executor)
    .await
}

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<Option<AgentRun>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, AgentRun>("SELECT * FROM dawnplane_agent_runs WHERE id = $1")
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub async fn claim<'e, E>(
    executor: E,
    id: Uuid,
    claim_id: Uuid,
    lease_seconds: i32,
) -> Result<Option<AgentRun>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, AgentRun>(
        "UPDATE dawnplane_agent_runs \
         SET status = $2, started_at = COALESCE(started_at, now()), attempts = attempts + 1, \
             claim_id = $3, lease_expires_at = now() + make_interval(secs => $4) \
         WHERE id = $1 AND (status = 'queued' OR \
             (status = 'running' AND (lease_expires_at IS NULL OR lease_expires_at <= now()))) \
         RETURNING *",
    )
    .bind(id)
    .bind(RunStatus::Running.as_str())
    .bind(claim_id)
    .bind(lease_seconds)
    .fetch_optional(executor)
    .await
}

pub async fn complete<'e, E>(
    executor: E,
    id: Uuid,
    claim_id: Uuid,
    status: RunStatus,
    output: Option<&Value>,
    error: Option<&str>,
) -> Result<Option<AgentRun>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, AgentRun>(
        "UPDATE dawnplane_agent_runs \
         SET status = $3, output = $4, error = $5, finished_at = now(), \
             claim_id = NULL, lease_expires_at = NULL \
         WHERE id = $1 AND claim_id = $2 RETURNING *",
    )
    .bind(id)
    .bind(claim_id)
    .bind(status.as_str())
    .bind(output)
    .bind(error)
    .fetch_optional(executor)
    .await
}

pub async fn release_claim<'e, E>(
    executor: E,
    id: Uuid,
    claim_id: Uuid,
    status: RunStatus,
    error: &str,
) -> Result<Option<AgentRun>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, AgentRun>(
        "UPDATE dawnplane_agent_runs \
         SET status = $3, error = $4, claim_id = NULL, lease_expires_at = NULL \
         WHERE id = $1 AND claim_id = $2 RETURNING *",
    )
    .bind(id)
    .bind(claim_id)
    .bind(status.as_str())
    .bind(error)
    .fetch_optional(executor)
    .await
}

pub async fn prepare_requeue<'e, E>(executor: E, id: Uuid) -> Result<Option<AgentRun>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, AgentRun>(
        "UPDATE dawnplane_agent_runs \
         SET status = $2, error = NULL, attempts = 0, started_at = NULL, finished_at = NULL, \
             claim_id = NULL, lease_expires_at = NULL \
         WHERE id = $1 AND status = $3 RETURNING *",
    )
    .bind(id)
    .bind(RunStatus::Queued.as_str())
    .bind(RunStatus::ReconciliationPending.as_str())
    .fetch_optional(executor)
    .await
}
