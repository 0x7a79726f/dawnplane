use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{User, UserCreatable};
use crate::operations;

use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route("/api/users", post(create_user))
        .route("/api/users/{user_id}", get(get_user))
}

async fn create_user(
    State(state): State<ApplicationState>,
    Json(request): Json<UserCreatable>,
) -> Result<(StatusCode, Json<User>), ApiError> {
    let user = operations::create_user(&state.pool, request).await?;
    Ok((StatusCode::CREATED, Json(user)))
}

async fn get_user(
    State(state): State<ApplicationState>,
    Path(user_id): Path<Uuid>,
) -> Result<Json<User>, ApiError> {
    Ok(Json(operations::get_user(&state.pool, user_id).await?))
}
