use sqlx::PgExecutor;
use uuid::Uuid;

use super::schema::{
    columns::{ID, KIND},
    tables::ACTORS,
};
use crate::models::ActorKind;

pub async fn create<'e, E>(executor: E, id: Uuid, kind: ActorKind) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!("INSERT INTO {ACTORS} ({ID}, {KIND}) VALUES ($1, $2)");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(kind)
        .execute(executor)
        .await?;
    Ok(())
}
