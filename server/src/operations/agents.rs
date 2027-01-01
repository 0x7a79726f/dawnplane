use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::agent_runtimes::AgentRuntimeRegistry;
use crate::infrastructure::postgres::{actors, agent_runtimes, agents, organizations};
use crate::models::{ActorKind, Agent, AgentCreatable, validate_agent};

use super::error::{OperationError, is_unique_violation};

pub async fn create_agent(
    pool: &PgPool,
    runtime_registry: &AgentRuntimeRegistry,
    request: AgentCreatable,
) -> Result<Agent, OperationError> {
    validate_agent(&request.name)?;
    let config = request.config.clone().unwrap_or_else(|| json!({}));
    if organizations::get_by_id(pool, request.organization_id)
        .await?
        .is_none()
    {
        return Err(OperationError::NotFound("organization"));
    }
    let runtime = agent_runtimes::get_by_id(pool, request.agent_runtime_id)
        .await?
        .filter(|runtime| runtime.organization_id == request.organization_id)
        .ok_or(OperationError::NotFound("agent runtime"))?;
    runtime_registry.validate_runtime_config(&runtime.kind, &runtime.config)?;
    runtime_registry.validate_agent_config(&runtime.kind, &config)?;
    let mut tx = pool.begin().await?;
    let actor_id = Uuid::new_v4();
    actors::create(&mut *tx, actor_id, ActorKind::Agent).await?;
    let agent = agents::create(
        &mut *tx,
        Uuid::new_v4(),
        request.organization_id,
        actor_id,
        &request,
        &config,
    )
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            OperationError::Conflict("agent name already exists".into())
        } else {
            OperationError::Database(err)
        }
    })?;
    tx.commit().await?;
    Ok(agent)
}

pub async fn list_agents(pool: &PgPool, user_id: Uuid) -> Result<Vec<Agent>, OperationError> {
    Ok(agents::list_for_user(pool, user_id).await?)
}

pub async fn get_agent(pool: &PgPool, id: Uuid) -> Result<Agent, OperationError> {
    agents::get_by_id(pool, id)
        .await?
        .ok_or(OperationError::NotFound("agent"))
}
