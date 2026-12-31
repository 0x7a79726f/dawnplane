use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

pub async fn resolve_location<'e, E>(
    executor: E,
    task_id: Uuid,
    organization_id: Uuid,
) -> Result<Option<String>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_scalar(
        "SELECT COALESCE(task.location, project.location) \
         FROM dawnplane_tasks AS task \
         JOIN dawnplane_projects AS project ON project.id = task.project_id \
         JOIN dawnplane_organizations AS organization ON organization.id = task.organization_id \
         WHERE task.id = $1 AND task.organization_id = $2 \
           AND NOT task.is_archived AND NOT project.is_archived AND NOT organization.is_archived \
         FOR SHARE OF organization",
    )
    .bind(task_id)
    .bind(organization_id)
    .fetch_optional(executor)
    .await
}

pub async fn add_dependency(
    pool: &PgPool,
    task_id: Uuid,
    depends_on_task_id: Uuid,
) -> Result<(), sqlx::Error> {
    let mut retries = 2;
    loop {
        let mut tx = pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
            .execute(&mut *tx)
            .await?;
        let result = sqlx::query(
            "INSERT INTO dawnplane_task_dependencies (organization_id, task_id, depends_on_task_id) \
             VALUES ((SELECT organization_id FROM dawnplane_tasks WHERE id = $1), $1, $2) \
             ON CONFLICT (task_id, depends_on_task_id) DO NOTHING",
        )
        .bind(task_id)
        .bind(depends_on_task_id)
        .execute(&mut *tx)
        .await;
        let result = match result {
            Ok(_) => tx.commit().await,
            Err(error) => {
                tx.rollback().await?;
                Err(error)
            }
        };
        if retries == 0
            || !result.as_ref().err().is_some_and(|error| {
                error
                    .as_database_error()
                    .and_then(|error| error.code())
                    .as_deref()
                    == Some("40001")
            })
        {
            return result;
        }
        retries -= 1;
    }
}
