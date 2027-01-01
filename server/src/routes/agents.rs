use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{Agent, AgentCreatable, AgentUpdatable, Permission};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::{ApiError, ApiJson as Json, ApiPath as Path, ApiSuccess, ok};

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route(
            "/api/organizations/{organization_id}/agents",
            get(list_agents).post(create_agent),
        )
        .route(
            "/api/organizations/{organization_id}/agents/{agent_id}",
            get(get_agent).patch(update_agent).delete(delete_agent),
        )
}

async fn create_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
    Json(request): Json<AgentCreatable>,
) -> Result<(StatusCode, ApiSuccess<Agent>), ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentManage)
        .await?;
    let agent =
        operations::create_agent(&state.pool, &state.agent_runtimes, organization_id, request)
            .await?;
    Ok((StatusCode::CREATED, ok(agent)))
}

async fn list_agents(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<ApiSuccess<Vec<Agent>>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentRead)
        .await?;
    Ok(ok(operations::list_agents_for_organization(
        &state.pool,
        organization_id,
    )
    .await?))
}

async fn get_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, agent_id)): Path<(Uuid, Uuid)>,
) -> Result<ApiSuccess<Agent>, ApiError> {
    let agent = operations::get_organization_agent(&state.pool, organization_id, agent_id).await?;
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentRead)
        .await?;
    Ok(ok(agent))
}

async fn update_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, agent_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<AgentUpdatable>,
) -> Result<ApiSuccess<Agent>, ApiError> {
    operations::get_organization_agent(&state.pool, organization_id, agent_id).await?;
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentManage)
        .await?;
    Ok(ok(operations::update_agent(
        &state.pool,
        &state.agent_runtimes,
        agent_id,
        request,
    )
    .await?))
}

async fn delete_agent(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, agent_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    operations::get_organization_agent(&state.pool, organization_id, agent_id).await?;
    state
        .authorization
        .require(user.id, organization_id, Permission::AgentManage)
        .await?;
    operations::delete_agent(&state.pool, agent_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
