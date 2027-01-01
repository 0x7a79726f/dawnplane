use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{PASSWORD_HASH, USER_ID},
    tables::USER_CREDENTIALS,
};

pub async fn create<'e, E>(
    executor: E,
    user_id: Uuid,
    password_hash: &str,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql =
        format!("INSERT INTO {USER_CREDENTIALS} ({USER_ID}, {PASSWORD_HASH}) VALUES ($1, $2)");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .bind(password_hash)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn get_password_hash<'e, E>(
    executor: E,
    user_id: Uuid,
) -> Result<Option<String>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("SELECT {PASSWORD_HASH} FROM {USER_CREDENTIALS} WHERE {USER_ID} = $1");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_optional(executor)
        .await
}
