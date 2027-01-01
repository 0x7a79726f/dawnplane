use sqlx::PgPool;
use uuid::Uuid;

use crate::infrastructure::postgres::{organization_users, organizations};
use crate::models::{
    Organization, OrganizationCreatable, OrganizationRole, OrganizationUpdatable,
    validate_organization,
};

use super::error::OperationError;

pub async fn create_organization(
    pool: &PgPool,
    creator_id: Uuid,
    request: OrganizationCreatable,
) -> Result<Organization, OperationError> {
    validate_organization(&request.name)?;
    let mut tx = pool.begin().await?;
    let organization = organizations::create(&mut *tx, Uuid::new_v4(), &request.name).await?;
    organization_users::create(
        &mut *tx,
        organization.id,
        creator_id,
        OrganizationRole::Admin,
    )
    .await?;
    tx.commit().await?;
    Ok(organization)
}

pub async fn get_organization(pool: &PgPool, id: Uuid) -> Result<Organization, OperationError> {
    organizations::get_by_id(pool, id)
        .await?
        .ok_or(OperationError::NotFound("organization"))
}

pub async fn list_organizations(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<Organization>, OperationError> {
    Ok(organizations::list_for_user(pool, user_id).await?)
}

pub async fn update_organization(
    pool: &PgPool,
    id: Uuid,
    request: OrganizationUpdatable,
) -> Result<Organization, OperationError> {
    let existing = get_organization(pool, id).await?;
    let name = request.name.as_deref().unwrap_or(&existing.name);
    validate_organization(name)?;
    organizations::update(pool, id, name)
        .await?
        .ok_or(OperationError::NotFound("organization"))
}

pub async fn archive_organization(pool: &PgPool, id: Uuid) -> Result<Organization, OperationError> {
    organizations::archive(pool, id)
        .await?
        .ok_or(OperationError::NotFound("organization"))
}
