use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{Permission, User, UserCreatable};
use crate::operations::{self, OperationError};

use super::authentication::AuthenticatedUser;
use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route("/api/users", post(create_user))
        .route("/api/users/{user_id}", get(get_user))
}

async fn create_user(
    State(state): State<ApplicationState>,
    AuthenticatedUser(actor): AuthenticatedUser,
    Json(request): Json<UserCreatable>,
) -> Result<(StatusCode, Json<User>), ApiError> {
    let organization_id = request.organization_id;
    let actor_role = state
        .authorization
        .require(actor.id, organization_id, Permission::MemberManage)
        .await?;
    if !actor_role.can_assign(request.role) {
        return Err(OperationError::Forbidden("insufficient permissions".into()).into());
    }
    let user = operations::create_user(&state.pool, request).await?;
    state
        .authorization
        .invalidate_role(organization_id, user.id)
        .await?;
    Ok((StatusCode::CREATED, Json(user)))
}

async fn get_user(
    State(state): State<ApplicationState>,
    AuthenticatedUser(actor): AuthenticatedUser,
    Path(user_id): Path<Uuid>,
) -> Result<Json<User>, ApiError> {
    let user = operations::get_user(&state.pool, user_id).await?;
    state
        .authorization
        .require_shared(actor.id, user.id, Permission::OrganizationRead)
        .await?;
    Ok(Json(user))
}
