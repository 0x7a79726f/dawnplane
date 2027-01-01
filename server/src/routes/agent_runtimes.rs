use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{AgentRuntime, AgentRuntimeCreatable, AgentRuntimeUpdatable, Permission};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::{ApiError, ApiJson as Json, ApiPath as Path, ApiSuccess, ok};

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route(
            "/api/organizations/{organization_id}/agent-runtimes",
            get(list_agent_runtimes).post(create_agent_runtime),
        )
        .route(
            "/api/organizations/{organization_id}/agent-runtimes/{agent_runtime_id}",
            get(get_agent_runtime)
                .patch(update_agent_runtime)
                .delete(delete_agent_runtime),
        )
}

async fn create_agent_runtime(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
    Json(request): Json<AgentRuntimeCreatable>,
) -> Result<(StatusCode, ApiSuccess<AgentRuntime>), ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentRuntimeManage)
        .await?;
    let runtime = operations::create_agent_runtime(
        &state.pool,
        &state.agent_runtimes,
        organization_id,
        request,
    )
    .await?;
    Ok((StatusCode::CREATED, ok(runtime)))
}

async fn list_agent_runtimes(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<ApiSuccess<Vec<AgentRuntime>>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentRuntimeManage)
        .await?;
    Ok(ok(operations::list_agent_runtimes_for_organization(
        &state.pool,
        organization_id,
    )
    .await?))
}

async fn get_agent_runtime(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, agent_runtime_id)): Path<(Uuid, Uuid)>,
) -> Result<ApiSuccess<AgentRuntime>, ApiError> {
    let runtime =
        operations::get_organization_agent_runtime(&state.pool, organization_id, agent_runtime_id)
            .await?;
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentRuntimeManage)
        .await?;
    Ok(ok(runtime))
}

async fn update_agent_runtime(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, agent_runtime_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<AgentRuntimeUpdatable>,
) -> Result<ApiSuccess<AgentRuntime>, ApiError> {
    operations::get_organization_agent_runtime(&state.pool, organization_id, agent_runtime_id)
        .await?;
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentRuntimeManage)
        .await?;
    Ok(ok(operations::update_agent_runtime(
        &state.pool,
        &state.agent_runtimes,
        agent_runtime_id,
        request,
    )
    .await?))
}

async fn delete_agent_runtime(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, agent_runtime_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    operations::get_organization_agent_runtime(&state.pool, organization_id, agent_runtime_id)
        .await?;
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentRuntimeManage)
        .await?;
    operations::delete_agent_runtime(&state.pool, agent_runtime_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
