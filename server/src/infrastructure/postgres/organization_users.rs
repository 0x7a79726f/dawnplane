use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{ORGANIZATION_ID, ROLE, USER_ID},
    tables::ORGANIZATION_USERS,
};
use crate::models::OrganizationRole;

pub async fn get_role<'e, E>(
    executor: E,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<Option<OrganizationRole>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT {ROLE} FROM {ORGANIZATION_USERS} \
         WHERE {ORGANIZATION_ID} = $1 AND {USER_ID} = $2"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .bind(user_id)
        .fetch_optional(executor)
        .await
}

pub async fn get_max_shared_role<'e, E>(
    executor: E,
    user_id: Uuid,
    target_user_id: Uuid,
) -> Result<Option<OrganizationRole>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT caller.{ROLE} FROM {ORGANIZATION_USERS} AS caller \
         JOIN {ORGANIZATION_USERS} AS target \
           ON target.{ORGANIZATION_ID} = caller.{ORGANIZATION_ID} \
         WHERE caller.{USER_ID} = $1 AND target.{USER_ID} = $2"
    );
    let roles = sqlx::query_scalar::<_, OrganizationRole>(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .bind(target_user_id)
        .fetch_all(executor)
        .await?;
    Ok(roles.into_iter().max_by_key(|role| role.as_i32()))
}

pub async fn create<'e, E>(
    executor: E,
    organization_id: Uuid,
    user_id: Uuid,
    role: OrganizationRole,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "INSERT INTO {ORGANIZATION_USERS} ({ORGANIZATION_ID}, {USER_ID}, {ROLE}) \
         VALUES ($1, $2, $3)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .bind(user_id)
        .bind(role)
        .execute(executor)
        .await?;
    Ok(())
}
