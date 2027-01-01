use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::OrganizationRole;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub actor_id: Uuid,
    pub email: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UserCreatable {
    pub organization_id: Uuid,
    pub role: OrganizationRole,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct MemberCreatable {
    pub role: OrganizationRole,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct MemberUpdatable {
    pub role: OrganizationRole,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrganizationMember {
    #[serde(flatten)]
    pub user: User,
    pub organization_id: Uuid,
    pub role: OrganizationRole,
}
