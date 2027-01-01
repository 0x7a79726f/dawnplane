use std::sync::Arc;

use sqlx::PgPool;
use uuid::Uuid;

use crate::infrastructure::postgres::organization_users;
use crate::models::{OrganizationRole, Permission};
use crate::operations::OperationError;

use super::{Cache, CacheError};

const ORG_ROLE_CACHE_TTL_SECONDS: u32 = 60;

fn org_role_cache_key(organization_id: Uuid, user_id: Uuid) -> String {
    format!("dawnplane:org_role:{organization_id}:{user_id}")
}

#[derive(Clone)]
pub struct AuthorizationService {
    pool: PgPool,
    cache: Arc<dyn Cache>,
}

impl AuthorizationService {
    pub fn new(pool: PgPool, cache: Arc<dyn Cache>) -> Self {
        Self { pool, cache }
    }

    pub async fn role(
        &self,
        user_id: Uuid,
        organization_id: Uuid,
    ) -> Result<Option<OrganizationRole>, OperationError> {
        let key = org_role_cache_key(organization_id, user_id);
        if let Some(bytes) = self.cache.get(&key).await?
            && let Some(role) = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|value| value.parse::<i32>().ok())
                .and_then(|value| OrganizationRole::try_from(value).ok())
        {
            return Ok(Some(role));
        }
        let role = organization_users::get_role(&self.pool, organization_id, user_id).await?;
        if let Some(role) = role {
            self.cache
                .set(
                    &key,
                    role.as_i32().to_string().as_bytes(),
                    ORG_ROLE_CACHE_TTL_SECONDS,
                )
                .await?;
        }
        Ok(role)
    }

    pub async fn require(
        &self,
        user_id: Uuid,
        organization_id: Uuid,
        permission: Permission,
    ) -> Result<OrganizationRole, OperationError> {
        let Some(role) = self.role(user_id, organization_id).await? else {
            return Err(forbidden());
        };
        if !role.allows(permission) {
            return Err(forbidden());
        }
        Ok(role)
    }

    pub async fn require_shared(
        &self,
        user_id: Uuid,
        target_user_id: Uuid,
        permission: Permission,
    ) -> Result<(), OperationError> {
        if user_id == target_user_id {
            return Ok(());
        }
        let role =
            organization_users::get_max_shared_role(&self.pool, user_id, target_user_id).await?;
        match role {
            Some(role) if role.allows(permission) => Ok(()),
            _ => Err(forbidden()),
        }
    }

    pub async fn invalidate_role(
        &self,
        organization_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), CacheError> {
        self.cache
            .delete(&org_role_cache_key(organization_id, user_id))
            .await
    }
}

fn forbidden() -> OperationError {
    OperationError::Forbidden("insufficient permissions".into())
}
