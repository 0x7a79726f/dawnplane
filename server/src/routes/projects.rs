use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{Permission, Project, ProjectCreatable, ProjectUpdatable};
use crate::operations::{self, OperationError};

use super::authentication::AuthenticatedUser;
use super::error::{ApiError, ApiJson as Json, ApiPath as Path, ApiSuccess, ok};

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route(
            "/api/organizations/{organization_id}/projects",
            get(list_organization_projects).post(create_organization_project),
        )
        .route(
            "/api/organizations/{organization_id}/projects/{project_id}",
            get(get_organization_project)
                .patch(update_organization_project)
                .delete(delete_organization_project),
        )
}

async fn create_organization_project(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
    Json(request): Json<ProjectCreatable>,
) -> Result<(StatusCode, ApiSuccess<Project>), ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::ProjectManage)
        .await?;
    let project = operations::create_project(&state.pool, Some(organization_id), request).await?;
    Ok((StatusCode::CREATED, ok(project)))
}

async fn list_organization_projects(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(organization_id): Path<Uuid>,
) -> Result<ApiSuccess<Vec<Project>>, ApiError> {
    state
        .authorization
        .require(user.id, organization_id, Permission::ProjectRead)
        .await?;
    Ok(ok(operations::list_projects_for_organization(
        &state.pool,
        organization_id,
    )
    .await?))
}

async fn get_organization_project(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, project_id)): Path<(Uuid, Uuid)>,
) -> Result<ApiSuccess<Project>, ApiError> {
    let project = operations::get_project(&state.pool, project_id).await?;
    if project.organization_id != organization_id {
        return Err(OperationError::NotFound("project").into());
    }
    state
        .authorization
        .require(user.id, organization_id, Permission::ProjectRead)
        .await?;
    Ok(ok(project))
}

async fn update_organization_project(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, project_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<ProjectUpdatable>,
) -> Result<ApiSuccess<Project>, ApiError> {
    let project = operations::get_project(&state.pool, project_id).await?;
    if project.organization_id != organization_id {
        return Err(OperationError::NotFound("project").into());
    }
    state
        .authorization
        .require(user.id, organization_id, Permission::ProjectManage)
        .await?;
    Ok(ok(operations::update_project(
        &state.pool,
        project_id,
        request,
    )
    .await?))
}

async fn delete_organization_project(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((organization_id, project_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let project = operations::get_project(&state.pool, project_id).await?;
    if project.organization_id != organization_id {
        return Err(OperationError::NotFound("project").into());
    }
    state
        .authorization
        .require(user.id, organization_id, Permission::ProjectManage)
        .await?;
    operations::delete_project(&state.pool, project_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
