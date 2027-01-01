use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::agent_runtimes::AgentRuntimeRegistry;
use crate::infrastructure::postgres::{agent_runtimes, organizations};
use crate::models::{AgentRuntime, AgentRuntimeCreatable, validate_agent_runtime};

use super::error::{OperationError, is_unique_violation};

pub async fn create_agent_runtime(
    pool: &PgPool,
    registry: &AgentRuntimeRegistry,
    request: AgentRuntimeCreatable,
) -> Result<AgentRuntime, OperationError> {
    validate_agent_runtime(&request.name)?;
    let config = request.config.clone().unwrap_or_else(|| json!({}));
    registry.validate_runtime_config(&request.kind, &config)?;
    if organizations::get_by_id(pool, request.organization_id)
        .await?
        .is_none()
    {
        return Err(OperationError::NotFound("organization"));
    }
    agent_runtimes::create(pool, Uuid::new_v4(), &request, &config)
        .await
        .map_err(|err| {
            if is_unique_violation(&err) {
                OperationError::Conflict("agent runtime name already exists".into())
            } else {
                OperationError::Database(err)
            }
        })
}

pub async fn list_agent_runtimes(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<AgentRuntime>, OperationError> {
    Ok(agent_runtimes::list_for_user(pool, user_id).await?)
}

pub async fn get_agent_runtime(pool: &PgPool, id: Uuid) -> Result<AgentRuntime, OperationError> {
    agent_runtimes::get_by_id(pool, id)
        .await?
        .ok_or(OperationError::NotFound("agent runtime"))
}
