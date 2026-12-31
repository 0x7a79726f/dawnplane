use sqlx::PgExecutor;
use uuid::Uuid;

pub async fn create<'e, E>(
    executor: E,
    organization_id: Uuid,
    user_id: Uuid,
    role: &str,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query(
        "INSERT INTO dawnplane_organization_users (organization_id, user_id, role) \
         VALUES ($1, $2, $3)",
    )
    .bind(organization_id)
    .bind(user_id)
    .bind(role)
    .execute(executor)
    .await?;
    Ok(())
}
