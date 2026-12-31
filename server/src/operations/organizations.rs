use sqlx::PgPool;
use uuid::Uuid;

use crate::infrastructure::postgres::organizations;
use crate::models::{Organization, OrganizationCreatable, validate_organization};

use super::error::OperationError;

pub async fn create_organization(
    pool: &PgPool,
    request: OrganizationCreatable,
) -> Result<Organization, OperationError> {
    validate_organization(&request.name)?;
    Ok(organizations::create(pool, Uuid::new_v4(), &request.name).await?)
}

pub async fn get_organization(pool: &PgPool, id: Uuid) -> Result<Organization, OperationError> {
    organizations::get_by_id(pool, id)
        .await?
        .ok_or(OperationError::NotFound("organization"))
}

pub async fn archive_organization(pool: &PgPool, id: Uuid) -> Result<Organization, OperationError> {
    organizations::archive(pool, id)
        .await?
        .ok_or(OperationError::NotFound("organization"))
}
