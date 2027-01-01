use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{AgentInvocable, AgentRun, Permission};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route("/api/agents/{agent_id}/runs", post(invoke_agent))
        .route("/api/runs/{run_id}", get(get_run))
        .route("/api/runs/{run_id}/requeue", post(requeue_agent_run))
}

async fn invoke_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(agent_id): Path<Uuid>,
    Json(request): Json<AgentInvocable>,
) -> Result<(StatusCode, Json<AgentRun>), ApiError> {
    let agent = operations::get_agent(&state.pool, agent_id).await?;
    state
        .authorization
        .require(user.id, agent.organization_id, Permission::AgentInvoke)
        .await?;
    let run =
        operations::invoke_agent(&state.pool, &state.agent_runtimes, agent_id, request).await?;
    Ok((StatusCode::ACCEPTED, Json(run)))
}

async fn get_run(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(run_id): Path<Uuid>,
) -> Result<Json<AgentRun>, ApiError> {
    let run = operations::get_run(&state.pool, run_id).await?;
    state
        .authorization
        .require(user.id, run.organization_id, Permission::RunRead)
        .await?;
    Ok(Json(run))
}

async fn requeue_agent_run(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(run_id): Path<Uuid>,
) -> Result<(StatusCode, Json<AgentRun>), ApiError> {
    let run = operations::get_run(&state.pool, run_id).await?;
    state
        .authorization
        .require(user.id, run.organization_id, Permission::RunManage)
        .await?;
    let run = operations::requeue_agent_run(&state.pool, run_id).await?;
    Ok((StatusCode::ACCEPTED, Json(run)))
}
