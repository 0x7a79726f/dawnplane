use axum::extract::State;
use serde::Serialize;

use crate::application::ApplicationState;

use super::error::{ApiError, ApiSuccess, ok};

#[derive(Serialize)]
pub(super) struct HealthResponse {
    status: &'static str,
}

pub(super) async fn healthz() -> ApiSuccess<HealthResponse> {
    ok(HealthResponse { status: "ok" })
}

pub(super) async fn readyz(
    State(state): State<ApplicationState>,
) -> Result<ApiSuccess<HealthResponse>, ApiError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await?;
    state
        .cache
        .ping()
        .await
        .map_err(|error| ApiError::ServiceUnavailable(error.to_string()))?;
    Ok(ok(HealthResponse { status: "ok" }))
}
