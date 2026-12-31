use sqlx::PgPool;
use uuid::Uuid;

use crate::infrastructure::postgres::{actors, organization_users, organizations, users};
use crate::models::{ActorKind, User, UserCreatable, validate_organization_role, validate_user};

use super::error::{OperationError, is_unique_violation};

pub async fn create_user(pool: &PgPool, request: UserCreatable) -> Result<User, OperationError> {
    validate_user(&request.name, &request.email)?;
    validate_organization_role(&request.role)?;
    if organizations::get_by_id(pool, request.organization_id)
        .await?
        .is_none()
    {
        return Err(OperationError::NotFound("organization"));
    }
    let mut tx = pool.begin().await?;
    let actor_id = Uuid::new_v4();
    actors::create(&mut *tx, actor_id, ActorKind::Human).await?;
    let user_id = Uuid::new_v4();
    let user = users::create(&mut *tx, user_id, actor_id, &request.email, &request.name)
        .await
        .map_err(|err| {
            if is_unique_violation(&err) {
                OperationError::Conflict("email already exists".into())
            } else {
                OperationError::Database(err)
            }
        })?;
    organization_users::create(&mut *tx, request.organization_id, user_id, &request.role).await?;
    tx.commit().await?;
    Ok(user)
}

pub async fn get_user(pool: &PgPool, id: Uuid) -> Result<User, OperationError> {
    users::get_by_id(pool, id)
        .await?
        .ok_or(OperationError::NotFound("user"))
}

pub async fn list_users(pool: &PgPool, organization_id: Uuid) -> Result<Vec<User>, OperationError> {
    if organizations::get_by_id(pool, organization_id)
        .await?
        .is_none()
    {
        return Err(OperationError::NotFound("organization"));
    }
    Ok(users::list_by_organization(pool, organization_id).await?)
}
