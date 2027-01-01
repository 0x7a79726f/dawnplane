use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{Organization, OrganizationCreatable, Permission, User};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route("/api/organizations", post(create_organization))
        .route(
            "/api/organizations/{organization_id}",
            get(get_organization),
        )
        .route(
            "/api/organizations/{organization_id}/users",
            get(list_users),
        )
        .route(
            "/api/organizations/{organization_id}/archive",
            post(archive_organization),
        )
}

async fn create_organization(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Json(request): Json<OrganizationCreatable>,
) -> Result<(StatusCode, Json<Organization>), ApiError> {
    let organization = operations::create_organization(&state.pool, user.id, request).await?;
    state
        .authorization
        .invalidate_role(organization.id, user.id)
        .await?;
    Ok((StatusCode::CREATED, Json(organization)))
}

async fn get_organization(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<Json<Organization>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationRead)
        .await?;
    Ok(Json(
        operations::get_organization(&state.pool, organization_id).await?,
    ))
}

async fn list_users(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<Json<Vec<User>>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationRead)
        .await?;
    Ok(Json(
        operations::list_users(&state.pool, organization_id).await?,
    ))
}

async fn archive_organization(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<Json<Organization>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationManage)
        .await?;
    Ok(Json(
        operations::archive_organization(&state.pool, organization_id).await?,
    ))
}
