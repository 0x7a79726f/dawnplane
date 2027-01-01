use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{Permission, Task, TaskCreatable, TaskUpdatable};
use crate::operations::{self, OperationError};

use super::authentication::AuthenticatedUser;
use super::error::{ApiError, ApiJson as Json, ApiPath as Path, ApiSuccess, ok};

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route(
            "/api/projects/{project_id}/tasks",
            get(list_project_tasks).post(create_project_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{task_id}",
            get(get_project_task)
                .patch(update_project_task)
                .delete(delete_project_task),
        )
}

async fn create_project_task(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(project_id): Path<Uuid>,
    Json(mut request): Json<TaskCreatable>,
) -> Result<(StatusCode, ApiSuccess<Task>), ApiError> {
    let project = operations::get_project(&state.pool, project_id).await?;
    state
        .authorization
        .require(user.id, project.organization_id, Permission::TaskManage)
        .await?;
    request.project_id = Some(project_id);
    let task = operations::create_task(&state.pool, user.actor_id, request).await?;
    Ok((StatusCode::CREATED, ok(task)))
}

async fn list_project_tasks(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path(project_id): Path<Uuid>,
) -> Result<ApiSuccess<Vec<Task>>, ApiError> {
    let project = operations::get_project(&state.pool, project_id).await?;
    state
        .authorization
        .require(user.id, project.organization_id, Permission::TaskRead)
        .await?;
    Ok(ok(operations::list_tasks_for_project(
        &state.pool,
        project_id,
    )
    .await?))
}

async fn get_project_task(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((project_id, task_id)): Path<(Uuid, Uuid)>,
) -> Result<ApiSuccess<Task>, ApiError> {
    let task = operations::get_task(&state.pool, task_id).await?;
    if task.project_id != project_id {
        return Err(OperationError::NotFound("task").into());
    }
    state
        .authorization
        .require(user.id, task.organization_id, Permission::TaskRead)
        .await?;
    Ok(ok(task))
}

async fn update_project_task(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((project_id, task_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<TaskUpdatable>,
) -> Result<ApiSuccess<Task>, ApiError> {
    let task = operations::get_task(&state.pool, task_id).await?;
    if task.project_id != project_id {
        return Err(OperationError::NotFound("task").into());
    }
    state
        .authorization
        .require(user.id, task.organization_id, Permission::TaskManage)
        .await?;
    Ok(ok(
        operations::update_task(&state.pool, task_id, request).await?
    ))
}

async fn delete_project_task(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    Path((project_id, task_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let task = operations::get_task(&state.pool, task_id).await?;
    if task.project_id != project_id {
        return Err(OperationError::NotFound("task").into());
    }
    state
        .authorization
        .require(user.id, task.organization_id, Permission::TaskManage)
        .await?;
    operations::delete_task(&state.pool, task_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
