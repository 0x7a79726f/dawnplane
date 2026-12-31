use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::Organization;

pub async fn archive(pool: &sqlx::PgPool, id: Uuid) -> Result<Option<Organization>, sqlx::Error> {
    sqlx::query_as::<_, Organization>(
        "UPDATE dawnplane_organizations SET is_archived = TRUE WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn create<'e, E>(executor: E, id: Uuid, name: &str) -> Result<Organization, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, Organization>(
        "INSERT INTO dawnplane_organizations (id, name) VALUES ($1, $2) RETURNING *",
    )
    .bind(id)
    .bind(name)
    .fetch_one(executor)
    .await
}

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<Option<Organization>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, Organization>("SELECT * FROM dawnplane_organizations WHERE id = $1")
        .bind(id)
        .fetch_optional(executor)
        .await
}
