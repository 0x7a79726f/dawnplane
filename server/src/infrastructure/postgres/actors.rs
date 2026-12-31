use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::ActorKind;

pub async fn create<'e, E>(executor: E, id: Uuid, kind: ActorKind) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query("INSERT INTO dawnplane_actors (id, kind) VALUES ($1, $2)")
        .bind(id)
        .bind(kind.as_str())
        .execute(executor)
        .await?;
    Ok(())
}
