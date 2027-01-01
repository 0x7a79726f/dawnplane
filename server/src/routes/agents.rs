use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{Agent, AgentCreatable, Permission};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route("/api/agents", get(list_agents).post(create_agent))
        .route("/api/agents/{agent_id}", get(get_agent))
}

async fn create_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Json(request): Json<AgentCreatable>,
) -> Result<(StatusCode, Json<Agent>), ApiError> {
    state
        .authorization
        .require(user.id, request.organization_id, Permission::AgentManage)
        .await?;
    let agent = operations::create_agent(&state.pool, &state.agent_runtimes, request).await?;
    Ok((StatusCode::CREATED, Json(agent)))
}

async fn list_agents(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
) -> Result<Json<Vec<Agent>>, ApiError> {
    Ok(Json(operations::list_agents(&state.pool, user.id).await?))
}

async fn get_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(agent_id): Path<Uuid>,
) -> Result<Json<Agent>, ApiError> {
    let agent = operations::get_agent(&state.pool, agent_id).await?;
    state
        .authorization
        .require(user.id, agent.organization_id, Permission::AgentRead)
        .await?;
    Ok(Json(agent))
}
