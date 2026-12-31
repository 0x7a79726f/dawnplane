use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{Agent, AgentCreatable};
use crate::operations;

use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route("/api/agents", get(list_agents).post(create_agent))
        .route("/api/agents/{agent_id}", get(get_agent))
}

async fn create_agent(
    State(state): State<ApplicationState>,
    Json(request): Json<AgentCreatable>,
) -> Result<(StatusCode, Json<Agent>), ApiError> {
    let agent = operations::create_agent(&state.pool, &state.agent_runtimes, request).await?;
    Ok((StatusCode::CREATED, Json(agent)))
}

async fn list_agents(State(state): State<ApplicationState>) -> Result<Json<Vec<Agent>>, ApiError> {
    Ok(Json(operations::list_agents(&state.pool).await?))
}

async fn get_agent(
    State(state): State<ApplicationState>,
    Path(agent_id): Path<Uuid>,
) -> Result<Json<Agent>, ApiError> {
    Ok(Json(operations::get_agent(&state.pool, agent_id).await?))
}
