use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{AgentRuntime, AgentRuntimeCreatable, Permission};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route(
            "/api/agent-runtimes",
            get(list_agent_runtimes).post(create_agent_runtime),
        )
        .route(
            "/api/agent-runtimes/{agent_runtime_id}",
            get(get_agent_runtime),
        )
}

async fn create_agent_runtime(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Json(request): Json<AgentRuntimeCreatable>,
) -> Result<(StatusCode, Json<AgentRuntime>), ApiError> {
    state
        .authorization
        .require(
            user.id,
            request.organization_id,
            Permission::AgentRuntimeManage,
        )
        .await?;
    let runtime =
        operations::create_agent_runtime(&state.pool, &state.agent_runtimes, request).await?;
    Ok((StatusCode::CREATED, Json(runtime)))
}

async fn list_agent_runtimes(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
) -> Result<Json<Vec<AgentRuntime>>, ApiError> {
    Ok(Json(
        operations::list_agent_runtimes(&state.pool, user.id).await?,
    ))
}

async fn get_agent_runtime(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(agent_runtime_id): Path<Uuid>,
) -> Result<Json<AgentRuntime>, ApiError> {
    let runtime = operations::get_agent_runtime(&state.pool, agent_runtime_id).await?;
    state
        .authorization
        .require(
            user.id,
            runtime.organization_id,
            Permission::AgentRuntimeManage,
        )
        .await?;
    Ok(Json(runtime))
}
