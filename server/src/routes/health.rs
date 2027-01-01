use axum::Json;
use axum::extract::State;
use serde::Serialize;

use crate::application::ApplicationState;

use super::error::ApiError;

#[derive(Serialize)]
pub(super) struct HealthResponse {
    status: &'static str,
}

pub(super) async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

pub(super) async fn readyz(
    State(state): State<ApplicationState>,
) -> Result<Json<HealthResponse>, ApiError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await?;
    state
        .cache
        .ping()
        .await
        .map_err(|error| ApiError::ServiceUnavailable(error.to_string()))?;
    Ok(Json(HealthResponse { status: "ok" }))
}
