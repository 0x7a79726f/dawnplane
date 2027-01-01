use chrono::{DateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{EXPIRES_AT, ID, REVOKED_AT, TOKEN_HASH, USER_ID},
    tables::{REFRESH_TOKENS, USERS},
};
use crate::models::User;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RefreshToken {
    pub id: Uuid,
    pub user_id: Uuid,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

pub async fn create<'e, E>(
    executor: E,
    id: Uuid,
    user_id: Uuid,
    token_hash: &str,
    expires_at: DateTime<Utc>,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "INSERT INTO {REFRESH_TOKENS} ({ID}, {USER_ID}, {TOKEN_HASH}, {EXPIRES_AT}) \
         VALUES ($1, $2, $3, $4)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(user_id)
        .bind(token_hash)
        .bind(expires_at)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn get_by_hash_for_update<'e, E>(
    executor: E,
    token_hash: &str,
) -> Result<Option<RefreshToken>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT {ID}, {USER_ID}, {EXPIRES_AT}, {REVOKED_AT} \
         FROM {REFRESH_TOKENS} WHERE {TOKEN_HASH} = $1 FOR UPDATE"
    );
    sqlx::query_as::<_, RefreshToken>(sqlx::AssertSqlSafe(sql))
        .bind(token_hash)
        .fetch_optional(executor)
        .await
}

pub async fn revoke<'e, E>(executor: E, id: Uuid) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("UPDATE {REFRESH_TOKENS} SET {REVOKED_AT} = now() WHERE {ID} = $1");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn revoke_all_for_user<'e, E>(executor: E, user_id: Uuid) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "UPDATE {REFRESH_TOKENS} SET {REVOKED_AT} = now() \
         WHERE {USER_ID} = $1 AND {REVOKED_AT} IS NULL"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn revoke_by_hash<'e, E>(
    executor: E,
    token_hash: &str,
) -> Result<Option<Uuid>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "UPDATE {REFRESH_TOKENS} SET {REVOKED_AT} = now() \
         WHERE {TOKEN_HASH} = $1 AND {REVOKED_AT} IS NULL RETURNING {ID}"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(token_hash)
        .fetch_optional(executor)
        .await
}

pub async fn get_active_user<'e, E>(
    executor: E,
    session_id: Uuid,
    user_id: Uuid,
) -> Result<Option<User>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT u.* FROM {USERS} AS u \
         JOIN {REFRESH_TOKENS} AS rt ON rt.{USER_ID} = u.{ID} \
         WHERE rt.{ID} = $1 AND rt.{USER_ID} = $2 \
           AND rt.{REVOKED_AT} IS NULL AND rt.{EXPIRES_AT} > now()"
    );
    sqlx::query_as::<_, User>(sqlx::AssertSqlSafe(sql))
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(executor)
        .await
}
