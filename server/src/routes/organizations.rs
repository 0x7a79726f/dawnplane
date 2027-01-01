use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{
    MemberCreatable, MemberUpdatable, Organization, OrganizationCreatable, OrganizationMember,
    OrganizationUpdatable, Permission,
};
use crate::operations;

use super::authentication::AuthenticatedUser;
use super::error::{ApiError, ApiJson as Json, ApiPath as Path, ApiSuccess, ok};

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route(
            "/api/organizations",
            get(list_organizations).post(create_organization),
        )
        .route(
            "/api/organizations/{organization_id}",
            get(get_organization)
                .patch(update_organization)
                .delete(delete_organization),
        )
        .route(
            "/api/organizations/{organization_id}/members",
            get(list_users).post(create_member),
        )
        .route(
            "/api/organizations/{organization_id}/members/{user_id}",
            get(get_member).patch(update_member).delete(delete_member),
        )
}

async fn create_organization(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Json(request): Json<OrganizationCreatable>,
) -> Result<(StatusCode, ApiSuccess<Organization>), ApiError> {
    let organization = operations::create_organization(&state.pool, user.id, request).await?;
    state
        .authorization
        .invalidate_role(organization.id, user.id)
        .await?;
    Ok((StatusCode::CREATED, ok(organization)))
}

async fn list_organizations(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
) -> Result<ApiSuccess<Vec<Organization>>, ApiError> {
    Ok(ok(
        operations::list_organizations(&state.pool, user.id).await?
    ))
}

async fn get_organization(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<ApiSuccess<Organization>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationRead)
        .await?;
    Ok(ok(operations::get_organization(
        &state.pool,
        organization_id,
    )
    .await?))
}

async fn update_organization(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
    Json(request): Json<OrganizationUpdatable>,
) -> Result<ApiSuccess<Organization>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationManage)
        .await?;
    Ok(ok(operations::update_organization(
        &state.pool,
        organization_id,
        request,
    )
    .await?))
}

async fn delete_organization(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationManage)
        .await?;
    operations::archive_organization(&state.pool, organization_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_users(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<ApiSuccess<Vec<OrganizationMember>>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationRead)
        .await?;
    Ok(ok(
        operations::list_members(&state.pool, organization_id).await?
    ))
}

async fn create_member(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
    Json(request): Json<MemberCreatable>,
) -> Result<(StatusCode, ApiSuccess<OrganizationMember>), ApiError> {
    let actor_role = state
        .authorization
        .require(user.id, organization_id, Permission::MemberManage)
        .await?;
    let member =
        operations::create_member(&state.pool, actor_role, organization_id, request).await?;
    state
        .authorization
        .invalidate_role(organization_id, member.user.id)
        .await?;
    Ok((StatusCode::CREATED, ok(member)))
}

async fn get_member(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<ApiSuccess<OrganizationMember>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::OrganizationRead)
        .await?;
    Ok(ok(operations::get_member(
        &state.pool,
        organization_id,
        user_id,
    )
    .await?))
}

async fn update_member(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, user_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<MemberUpdatable>,
) -> Result<ApiSuccess<OrganizationMember>, ApiError> {
    let actor_role = state
        .authorization
        .require(user.id, organization_id, Permission::MemberManage)
        .await?;
    let member = operations::update_member(
        &state.pool,
        actor_role,
        organization_id,
        user_id,
        request.role,
    )
    .await?;
    state
        .authorization
        .invalidate_role(organization_id, user_id)
        .await?;
    Ok(ok(member))
}

async fn delete_member(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let actor_role = state
        .authorization
        .require(user.id, organization_id, Permission::MemberManage)
        .await?;
    operations::delete_member(&state.pool, actor_role, organization_id, user_id).await?;
    state
        .authorization
        .invalidate_role(organization_id, user_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
