use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{ACTOR_ID, CREATED_AT, EMAIL, ID, NAME, ORGANIZATION_ID, USER_ID},
    tables::{ORGANIZATION_USERS, USERS},
};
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
    let sql = format!(
        "INSERT INTO {USERS} ({ID}, {ACTOR_ID}, {EMAIL}, {NAME}) \
         VALUES ($1, $2, $3, $4) RETURNING *"
    );
    sqlx::query_as::<_, User>(sqlx::AssertSqlSafe(sql))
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
    let sql = format!("SELECT * FROM {USERS} WHERE {ID} = $1");
    sqlx::query_as::<_, User>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub async fn get_by_email<'e, E>(executor: E, email: &str) -> Result<Option<User>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("SELECT * FROM {USERS} WHERE {EMAIL} = $1");
    sqlx::query_as::<_, User>(sqlx::AssertSqlSafe(sql))
        .bind(email)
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
    let sql = format!(
        "SELECT u.* FROM {USERS} AS u \
         JOIN {ORGANIZATION_USERS} AS ou ON ou.{USER_ID} = u.{ID} \
         WHERE ou.{ORGANIZATION_ID} = $1 \
         ORDER BY u.{CREATED_AT}, u.{ID}"
    );
    sqlx::query_as::<_, User>(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .fetch_all(executor)
        .await
}
