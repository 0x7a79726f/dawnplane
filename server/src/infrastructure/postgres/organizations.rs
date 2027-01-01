use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{ID, IS_ARCHIVED, NAME},
    tables::ORGANIZATIONS,
};
use crate::models::Organization;

pub async fn archive(pool: &sqlx::PgPool, id: Uuid) -> Result<Option<Organization>, sqlx::Error> {
    let sql =
        format!("UPDATE {ORGANIZATIONS} SET {IS_ARCHIVED} = TRUE WHERE {ID} = $1 RETURNING *");
    sqlx::query_as::<_, Organization>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn create<'e, E>(executor: E, id: Uuid, name: &str) -> Result<Organization, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("INSERT INTO {ORGANIZATIONS} ({ID}, {NAME}) VALUES ($1, $2) RETURNING *");
    sqlx::query_as::<_, Organization>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(name)
        .fetch_one(executor)
        .await
}

pub async fn get_by_id<'e, E>(executor: E, id: Uuid) -> Result<Option<Organization>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("SELECT * FROM {ORGANIZATIONS} WHERE {ID} = $1");
    sqlx::query_as::<_, Organization>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(executor)
        .await
}
