use dawnplane::infrastructure::postgres::schema::{columns::*, tables::*};
use dawnplane::models::{ActorKind, OrganizationRole, RunStatus, SessionStatus, TaskStatus};
use sqlx::PgPool;
use uuid::Uuid;

fn is_unique_violation(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .is_some_and(|db| db.is_unique_violation())
}

async fn create_actor(pool: &PgPool, kind: ActorKind) -> Uuid {
    let actor_id = Uuid::new_v4();
    let sql = format!("INSERT INTO {ACTORS} ({ID}, {KIND}) VALUES ($1, $2)");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(actor_id)
        .bind(kind)
        .execute(pool)
        .await
        .unwrap();
    actor_id
}

async fn create_organization(pool: &PgPool) -> Uuid {
    let organization_id = Uuid::new_v4();
    let sql = format!("INSERT INTO {ORGANIZATIONS} ({ID}, {NAME}) VALUES ($1, 'Org')");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .execute(pool)
        .await
        .unwrap();
    organization_id
}

async fn create_agent_runtime(pool: &PgPool, organization_id: Uuid) -> Uuid {
    let runtime_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {AGENT_RUNTIMES} ({ID}, {ORGANIZATION_ID}, {NAME}, {KIND}, {CONFIG}) \
         VALUES ($1, $2, $3, 'opencode', $4::jsonb)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(runtime_id)
        .bind(organization_id)
        .bind(format!("runtime-{runtime_id}"))
        .bind(r#"{"base_url":"http://127.0.0.1:4096"}"#)
        .execute(pool)
        .await
        .unwrap();
    runtime_id
}

async fn create_agent_with_runtime(
    pool: &PgPool,
    organization_id: Uuid,
    agent_runtime_id: Uuid,
) -> Uuid {
    let actor_id = create_actor(pool, ActorKind::Agent).await;
    let agent_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {AGENTS} ({ID}, {ORGANIZATION_ID}, {ACTOR_ID}, {NAME}, {AGENT_RUNTIME_ID}) \
         VALUES ($1, $2, $3, $4, $5)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(agent_id)
        .bind(organization_id)
        .bind(actor_id)
        .bind(format!("agent-{agent_id}"))
        .bind(agent_runtime_id)
        .execute(pool)
        .await
        .unwrap();
    agent_id
}

async fn create_agent(pool: &PgPool, organization_id: Uuid) -> Uuid {
    let runtime_id = create_agent_runtime(pool, organization_id).await;
    create_agent_with_runtime(pool, organization_id, runtime_id).await
}

async fn create_task(pool: &PgPool, organization_id: Uuid) -> Uuid {
    let creator_id = create_actor(pool, ActorKind::Human).await;
    let project_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {PROJECTS} ({ID}, {ORGANIZATION_ID}, {NAME}, {LOCATION}) \
         VALUES ($1, $2, 'Project', '/workspace')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(project_id)
        .bind(organization_id)
        .execute(pool)
        .await
        .unwrap();
    let conversation_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {CONVERSATIONS} ({ID}, {ORGANIZATION_ID}, {TITLE}) \
         VALUES ($1, $2, 'Task')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(conversation_id)
        .bind(organization_id)
        .execute(pool)
        .await
        .unwrap();
    let task_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {TASKS} \
         ({ID}, {PROJECT_ID}, {CONVERSATION_ID}, {TITLE}, {STATUS}, {CREATED_BY_ACTOR_ID}, {ORGANIZATION_ID}) \
         VALUES ($1, $2, $3, 'Task', $4, $5, $6)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(task_id)
        .bind(project_id)
        .bind(conversation_id)
        .bind(TaskStatus::Pending)
        .bind(creator_id)
        .bind(organization_id)
        .execute(pool)
        .await
        .unwrap();
    task_id
}

fn assert_foreign_key_violation(result: Result<sqlx::postgres::PgQueryResult, sqlx::Error>) {
    let error = result.unwrap_err();
    assert!(
        error
            .as_database_error()
            .unwrap()
            .is_foreign_key_violation(),
        "{error}"
    );
}

#[sqlx::test]
async fn core_tables_exist(pool: PgPool) {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name FROM information_schema.tables \
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE' \
         ORDER BY table_name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for expected in [
        ACTORS,
        AGENT_RUNS,
        AGENT_RUNTIMES,
        AGENT_SESSIONS,
        AGENTS,
        CONVERSATIONS,
        MESSAGE_MENTIONS,
        MESSAGES,
        ORGANIZATION_USERS,
        ORGANIZATIONS,
        PROJECTS,
        REFRESH_TOKENS,
        TASK_DEPENDENCIES,
        TASKS,
        USER_CREDENTIALS,
        USERS,
    ] {
        assert!(
            tables.iter().any(|table| table == expected),
            "missing table {expected}; got {tables:?}"
        );
    }
}

#[sqlx::test]
async fn agent_runtimes_are_scoped_to_organization_and_referenced_runtime_is_protected(
    pool: PgPool,
) {
    let organization_id = create_organization(&pool).await;
    let foreign_organization_id = create_organization(&pool).await;
    let runtime_id = create_agent_runtime(&pool, organization_id).await;
    create_agent_with_runtime(&pool, organization_id, runtime_id).await;
    create_agent_with_runtime(&pool, organization_id, runtime_id).await;
    let foreign_runtime_id = create_agent_runtime(&pool, foreign_organization_id).await;
    let actor_id = create_actor(&pool, ActorKind::Agent).await;
    let sql = format!(
        "INSERT INTO {AGENTS} \
         ({ID}, {ORGANIZATION_ID}, {ACTOR_ID}, {NAME}, {AGENT_RUNTIME_ID}) \
         VALUES ($1, $2, $3, $4, $5)"
    );
    assert_foreign_key_violation(
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(Uuid::new_v4())
            .bind(organization_id)
            .bind(actor_id)
            .bind(format!("foreign-agent-{actor_id}"))
            .bind(foreign_runtime_id)
            .execute(&pool)
            .await,
    );
    let sql = format!("SELECT {ID} FROM {AGENTS} WHERE {AGENT_RUNTIME_ID} = $1 LIMIT 1");
    let existing_agent: Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(runtime_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_foreign_key_violation(
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {AGENTS} SET {AGENT_RUNTIME_ID} = $2 WHERE {ID} = $1"
        )))
        .bind(existing_agent)
        .bind(foreign_runtime_id)
        .execute(&pool)
        .await,
    );
    let sql = format!("DELETE FROM {AGENT_RUNTIMES} WHERE {ID} = $1");
    let error = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(runtime_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some("23001")
    );
    let unused_runtime_id = create_agent_runtime(&pool, organization_id).await;
    let sql = format!("DELETE FROM {AGENT_RUNTIMES} WHERE {ID} = $1");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(unused_runtime_id)
        .execute(&pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn message_full_text_search_matches_relevant_messages(pool: PgPool) {
    let sender_id = create_actor(&pool, ActorKind::Human).await;
    let organization_id = create_organization(&pool).await;
    let conversation_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {CONVERSATIONS} ({ID}, {ORGANIZATION_ID}, {TITLE}) \
         VALUES ($1, $2, 'Ops')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(conversation_id)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let relevant_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {MESSAGES} \
         ({ID}, {CONVERSATION_ID}, {SENDER_ID}, {ORGANIZATION_ID}, {CONTENT}) \
         VALUES ($1, $2, $3, $4, 'We should deploy the pipeline tonight')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(relevant_id)
        .bind(conversation_id)
        .bind(sender_id)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!(
        "INSERT INTO {MESSAGES} \
         ({ID}, {CONVERSATION_ID}, {SENDER_ID}, {ORGANIZATION_ID}, {CONTENT}) \
         VALUES ($1, $2, $3, $4, 'Lunch was good')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(Uuid::new_v4())
        .bind(conversation_id)
        .bind(sender_id)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!(
        "SELECT {ID} FROM {MESSAGES} \
         WHERE {CONVERSATION_ID} = $1 \
           AND {CONTENT_TSV} @@ websearch_to_tsquery('english', $2)"
    );
    let found: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(conversation_id)
        .bind("deploy pipeline")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(found, vec![relevant_id]);
}

#[sqlx::test]
async fn session_allows_only_one_active_run(pool: PgPool) {
    let organization_id = create_organization(&pool).await;
    let agent_id = create_agent(&pool, organization_id).await;
    let task_id = create_task(&pool, organization_id).await;
    let session_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {AGENT_SESSIONS} \
         ({ID}, {TASK_ID}, {AGENT_ID}, {STATUS}, {ORGANIZATION_ID}, {LOCATION}) \
         VALUES ($1, $2, $3, $4, $5, '/workspace')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(session_id)
        .bind(task_id)
        .bind(agent_id)
        .bind(SessionStatus::Idle)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!(
        "INSERT INTO {AGENT_RUNS} \
         ({ID}, {AGENT_ID}, {SESSION_ID}, {STATUS}, {ORGANIZATION_ID}) \
         VALUES ($1, $2, $3, $4, $5)"
    );
    let run_id = Uuid::new_v4();
    sqlx::query(sqlx::AssertSqlSafe(sql.clone()))
        .bind(run_id)
        .bind(agent_id)
        .bind(session_id)
        .bind(RunStatus::Queued)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let duplicate = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(Uuid::new_v4())
        .bind(agent_id)
        .bind(session_id)
        .bind(RunStatus::Queued)
        .bind(organization_id)
        .execute(&pool)
        .await;
    assert!(matches!(&duplicate, Err(err) if is_unique_violation(err)));
    let other_agent = create_agent(&pool, organization_id).await;
    let sql = format!(
        "INSERT INTO {AGENT_RUNS} \
         ({ID}, {AGENT_ID}, {SESSION_ID}, {STATUS}, {ORGANIZATION_ID}) \
         VALUES ($1, $2, $3, $4, $5)"
    );
    assert_foreign_key_violation(
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(Uuid::new_v4())
            .bind(other_agent)
            .bind(session_id)
            .bind(RunStatus::Succeeded)
            .bind(organization_id)
            .execute(&pool)
            .await,
    );
    let sql = format!("UPDATE {AGENT_RUNS} SET {STATUS} = $1 WHERE {ID} = $2");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(RunStatus::Succeeded)
        .bind(run_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!(
        "INSERT INTO {AGENT_RUNS} \
         ({ID}, {AGENT_ID}, {SESSION_ID}, {STATUS}, {ORGANIZATION_ID}) \
         VALUES ($1, $2, $3, $4, $5)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(Uuid::new_v4())
        .bind(agent_id)
        .bind(session_id)
        .bind(RunStatus::Queued)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn task_can_be_inserted_with_server_status(pool: PgPool) {
    let task_id = create_task(&pool, create_organization(&pool).await).await;
    let sql = format!("SELECT {STATUS} FROM {TASKS} WHERE {ID} = $1");
    let status: TaskStatus = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(task_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, TaskStatus::Pending);
}

#[sqlx::test]
async fn parent_task_is_cleared_when_parent_deleted(pool: PgPool) {
    let organization_id = create_organization(&pool).await;
    let parent_id = create_task(&pool, organization_id).await;
    let sql = format!("SELECT {CONVERSATION_ID} FROM {TASKS} WHERE {ID} = $1");
    let conversation_id: Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(parent_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let sql = format!("SELECT {PROJECT_ID} FROM {TASKS} WHERE {ID} = $1");
    let project_id: Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(parent_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let creator_id = create_actor(&pool, ActorKind::Human).await;
    let child_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {TASKS} \
         ({ID}, {PROJECT_ID}, {CONVERSATION_ID}, {PARENT_TASK_ID}, {TITLE}, {STATUS}, {CREATED_BY_ACTOR_ID}, {ORGANIZATION_ID}) \
         VALUES ($1, $2, $3, $4, 'Child', $5, $6, $7)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(child_id)
        .bind(project_id)
        .bind(conversation_id)
        .bind(parent_id)
        .bind(TaskStatus::Pending)
        .bind(creator_id)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!("DELETE FROM {TASKS} WHERE {ID} = $1");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(parent_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!("SELECT {PARENT_TASK_ID} FROM {TASKS} WHERE {ID} = $1");
    let parent: Option<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(child_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(parent, None);
}

#[sqlx::test]
async fn deleting_empty_organization_cascades_membership_and_keeps_profiles(pool: PgPool) {
    let organization_id = create_organization(&pool).await;
    let user_actor_id = create_actor(&pool, ActorKind::Human).await;
    let user_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {USERS} ({ID}, {ACTOR_ID}, {EMAIL}, {NAME}) \
         VALUES ($1, $2, 'ada@example.com', 'Ada')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .bind(user_actor_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!(
        "INSERT INTO {ORGANIZATION_USERS} ({ORGANIZATION_ID}, {USER_ID}, {ROLE}) \
         VALUES ($1, $2, $3)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .bind(user_id)
        .bind(OrganizationRole::Member)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!("DELETE FROM {ORGANIZATIONS} WHERE {ID} = $1");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!("SELECT count(*) FROM {ORGANIZATION_USERS}");
    let organization_user_count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&pool)
        .await
        .unwrap();
    let sql = format!("SELECT count(*) FROM {USERS}");
    let user_count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&pool)
        .await
        .unwrap();
    let sql = format!("SELECT count(*) FROM {ACTORS}");
    let actor_count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(organization_user_count, 0);
    assert_eq!(user_count, 1);
    assert_eq!(actor_count, 1);
}

#[sqlx::test]
async fn deleting_conversation_cascades_to_messages(pool: PgPool) {
    let sender_id = create_actor(&pool, ActorKind::Human).await;
    let organization_id = create_organization(&pool).await;
    let conversation_id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {CONVERSATIONS} ({ID}, {ORGANIZATION_ID}, {TITLE}) \
         VALUES ($1, $2, 'Temp')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(conversation_id)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!(
        "INSERT INTO {MESSAGES} \
         ({ID}, {CONVERSATION_ID}, {SENDER_ID}, {ORGANIZATION_ID}, {CONTENT}) \
         VALUES ($1, $2, $3, $4, 'hello')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(Uuid::new_v4())
        .bind(conversation_id)
        .bind(sender_id)
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!("DELETE FROM {CONVERSATIONS} WHERE {ID} = $1");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(conversation_id)
        .execute(&pool)
        .await
        .unwrap();
    let sql = format!("SELECT count(*) FROM {MESSAGES}");
    let remaining: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);
}

#[sqlx::test]
async fn tasks_and_messages_cannot_reference_foreign_conversations(pool: PgPool) {
    let organization = create_organization(&pool).await;
    let foreign_organization = create_organization(&pool).await;
    let task = create_task(&pool, organization).await;
    let other_task = create_task(&pool, organization).await;
    let foreign_task = create_task(&pool, foreign_organization).await;
    let foreign_agent = create_agent(&pool, foreign_organization).await;
    for query in [
        format!(
            "UPDATE {TASKS} SET {CONVERSATION_ID} = \
             (SELECT {CONVERSATION_ID} FROM {TASKS} WHERE {ID} = $2) WHERE {ID} = $1"
        ),
        format!("UPDATE {TASKS} SET {PARENT_TASK_ID} = $2 WHERE {ID} = $1"),
    ] {
        assert_foreign_key_violation(
            sqlx::query(sqlx::AssertSqlSafe(query))
                .bind(task)
                .bind(foreign_task)
                .execute(&pool)
                .await,
        );
    }
    let sql = format!("UPDATE {TASKS} SET {ASSIGNEE_AGENT_ID} = $2 WHERE {ID} = $1");
    assert_foreign_key_violation(
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(task)
            .bind(foreign_agent)
            .execute(&pool)
            .await,
    );
    let sql = format!(
        "INSERT INTO {AGENT_SESSIONS} \
         ({ID}, {ORGANIZATION_ID}, {TASK_ID}, {AGENT_ID}, {STATUS}, {LOCATION}) \
         VALUES ($1, $2, $3, $4, $5, '/workspace')"
    );
    assert_foreign_key_violation(
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(Uuid::new_v4())
            .bind(foreign_organization)
            .bind(task)
            .bind(foreign_agent)
            .bind(SessionStatus::Idle)
            .execute(&pool)
            .await,
    );
    let parent = Uuid::new_v4();
    let insert_message = format!(
        "INSERT INTO {MESSAGES} \
         ({ID}, {ORGANIZATION_ID}, {CONVERSATION_ID}, {SENDER_ID}, {PARENT_MESSAGE_ID}, {CONTENT}) \
         SELECT $1, {ORGANIZATION_ID}, {CONVERSATION_ID}, {CREATED_BY_ACTOR_ID}, $3, 'message' \
         FROM {TASKS} WHERE {ID} = $2"
    );
    sqlx::query(sqlx::AssertSqlSafe(insert_message.clone()))
        .bind(parent)
        .bind(task)
        .bind(None::<Uuid>)
        .execute(&pool)
        .await
        .unwrap();
    assert_foreign_key_violation(
        sqlx::query(sqlx::AssertSqlSafe(insert_message))
            .bind(Uuid::new_v4())
            .bind(other_task)
            .bind(parent)
            .execute(&pool)
            .await,
    );
}

#[sqlx::test]
async fn dependencies_reject_cycles_even_under_concurrent_writes(pool: PgPool) {
    use dawnplane::infrastructure::postgres::tasks::add_dependency;

    let organization = create_organization(&pool).await;
    let first = create_task(&pool, organization).await;
    let second = create_task(&pool, organization).await;
    let third = create_task(&pool, organization).await;
    let foreign = create_task(&pool, create_organization(&pool).await).await;
    assert_eq!(
        add_dependency(&pool, first, first)
            .await
            .unwrap_err()
            .as_database_error()
            .unwrap()
            .constraint(),
        Some("dawnplane_task_dependencies_acyclic"),
    );
    assert!(
        add_dependency(&pool, first, foreign)
            .await
            .unwrap_err()
            .as_database_error()
            .unwrap()
            .is_foreign_key_violation()
    );
    add_dependency(&pool, first, second).await.unwrap();
    let (forward, backward) = tokio::join!(
        add_dependency(&pool, second, third),
        add_dependency(&pool, third, first),
    );
    let error = match (forward, backward) {
        (Ok(()), Err(error)) | (Err(error), Ok(())) => error,
        other => panic!("expected exactly one rejected edge: {other:?}"),
    };
    assert_eq!(
        error.as_database_error().unwrap().constraint(),
        Some("dawnplane_task_dependencies_acyclic")
    );
}
