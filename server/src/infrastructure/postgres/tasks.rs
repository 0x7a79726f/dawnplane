use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use super::schema::{
    columns::{
        DEPENDS_ON_TASK_ID, ID, IS_ARCHIVED, LOCATION, ORGANIZATION_ID, PROJECT_ID, TASK_ID,
    },
    tables::{ORGANIZATIONS, PROJECTS, TASK_DEPENDENCIES, TASKS},
};

pub async fn resolve_location<'e, E>(
    executor: E,
    task_id: Uuid,
    organization_id: Uuid,
) -> Result<Option<String>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "SELECT COALESCE(t.{LOCATION}, p.{LOCATION}) \
         FROM {TASKS} AS t \
         JOIN {PROJECTS} AS p ON p.{ID} = t.{PROJECT_ID} \
         JOIN {ORGANIZATIONS} AS o ON o.{ID} = t.{ORGANIZATION_ID} \
         WHERE t.{ID} = $1 AND t.{ORGANIZATION_ID} = $2 \
           AND NOT t.{IS_ARCHIVED} AND NOT p.{IS_ARCHIVED} AND NOT o.{IS_ARCHIVED} \
         FOR SHARE OF o"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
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
        let sql = format!(
            "INSERT INTO {TASK_DEPENDENCIES} ({ORGANIZATION_ID}, {TASK_ID}, {DEPENDS_ON_TASK_ID}) \
             VALUES ((SELECT {ORGANIZATION_ID} FROM {TASKS} WHERE {ID} = $1), $1, $2) \
             ON CONFLICT ({TASK_ID}, {DEPENDS_ON_TASK_ID}) DO NOTHING"
        );
        let result = sqlx::query(sqlx::AssertSqlSafe(sql))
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
