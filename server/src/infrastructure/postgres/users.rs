use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::User;

pub async fn create<'e, E>(
    executor: E,
    id: Uuid,
    actor_id: Uuid,
    email: &str,
    name: &str,
) -> Result<User, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, User>(
        "INSERT INTO dawnplane_users (id, actor_id, email, name) \
         VALUES ($1, $2, $3, $4) RETURNING *",
    )
    .bind(id)
    .bind(actor_id)
    .bind(email)
    .bind(name)
    .fetch_one(executor)
    .await
}

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<Option<User>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, User>("SELECT * FROM dawnplane_users WHERE id = $1")
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub async fn list_by_organization<'e, E>(
    executor: E,
    organization_id: Uuid,
) -> Result<Vec<User>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, User>(
        "SELECT users.* FROM dawnplane_users AS users \
         JOIN dawnplane_organization_users AS memberships ON memberships.user_id = users.id \
         WHERE memberships.organization_id = $1 \
         ORDER BY users.created_at, users.id",
    )
    .bind(organization_id)
    .fetch_all(executor)
    .await
}
