use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{AgentInvocable, AgentRun, Permission};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::{ApiError, ApiJson as Json, ApiPath as Path, ApiSuccess, ok};

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route(
            "/api/organizations/{organization_id}/agents/{agent_id}/runs",
            post(invoke_agent),
        )
        .route("/api/runs/{run_id}/requeue", post(requeue_agent_run))
}

async fn invoke_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, agent_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<AgentInvocable>,
) -> Result<(StatusCode, ApiSuccess<AgentRun>), ApiError> {
    operations::get_organization_agent(&state.pool, organization_id, agent_id).await?;
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentInvoke)
        .await?;
    let run =
        operations::invoke_agent(&state.pool, &state.agent_runtimes, agent_id, request).await?;
    Ok((StatusCode::ACCEPTED, ok(run)))
}

async fn requeue_agent_run(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(run_id): Path<Uuid>,
) -> Result<(StatusCode, ApiSuccess<AgentRun>), ApiError> {
    let run = operations::get_run(&state.pool, run_id).await?;
    state
        .authorization
        .require(user.id, run.organization_id, Permission::RunManage)
        .await?;
    let run = operations::requeue_agent_run(&state.pool, run_id).await?;
    Ok((StatusCode::ACCEPTED, ok(run)))
}
