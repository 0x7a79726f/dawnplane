use dawnplane::models::{ActorKind, RunStatus, SessionStatus, TaskStatus};
use sqlx::PgPool;
use uuid::Uuid;

fn is_unique_violation(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .is_some_and(|db| db.is_unique_violation())
}

async fn create_actor(pool: &PgPool, kind: ActorKind) -> Uuid {
    let actor_id = Uuid::new_v4();
    sqlx::query("INSERT INTO dawnplane_actors (id, kind) VALUES ($1, $2)")
        .bind(actor_id)
        .bind(kind.as_str())
        .execute(pool)
        .await
        .unwrap();
    actor_id
}

async fn create_organization(pool: &PgPool) -> Uuid {
    let organization_id = Uuid::new_v4();
    sqlx::query("INSERT INTO dawnplane_organizations (id, name) VALUES ($1, 'Org')")
        .bind(organization_id)
        .execute(pool)
        .await
        .unwrap();
    organization_id
}

async fn create_agent(pool: &PgPool, organization_id: Uuid) -> Uuid {
    let actor_id = create_actor(pool, ActorKind::Agent).await;
    let agent_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_agents (id, organization_id, actor_id, name, runtime) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(agent_id)
    .bind(organization_id)
    .bind(actor_id)
    .bind(format!("agent-{agent_id}"))
    .bind("test-runtime")
    .execute(pool)
    .await
    .unwrap();
    agent_id
}

async fn create_task(pool: &PgPool, organization_id: Uuid) -> Uuid {
    let creator_id = create_actor(pool, ActorKind::Human).await;
    let project_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_projects (id, organization_id, name, location) \
         VALUES ($1, $2, 'Project', '/workspace')",
    )
    .bind(project_id)
    .bind(organization_id)
    .execute(pool)
    .await
    .unwrap();
    let conversation_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_conversations (id, organization_id, title) VALUES ($1, $2, 'Task')",
    )
    .bind(conversation_id)
    .bind(organization_id)
    .execute(pool)
    .await
    .unwrap();
    let task_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_tasks \
         (id, project_id, conversation_id, title, status, created_by_actor_id, organization_id) \
         VALUES ($1, $2, $3, 'Task', $4, $5, $6)",
    )
    .bind(task_id)
    .bind(project_id)
    .bind(conversation_id)
    .bind(TaskStatus::Pending.as_str())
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
        "dawnplane_actors",
        "dawnplane_agent_runs",
        "dawnplane_agent_sessions",
        "dawnplane_agents",
        "dawnplane_conversations",
        "dawnplane_message_mentions",
        "dawnplane_messages",
        "dawnplane_organization_users",
        "dawnplane_organizations",
        "dawnplane_projects",
        "dawnplane_task_dependencies",
        "dawnplane_tasks",
        "dawnplane_users",
    ] {
        assert!(
            tables.iter().any(|table| table == expected),
            "missing table {expected}; got {tables:?}"
        );
    }
}

#[sqlx::test]
async fn message_full_text_search_matches_relevant_messages(pool: PgPool) {
    let sender_id = create_actor(&pool, ActorKind::Human).await;
    let organization_id = create_organization(&pool).await;
    let conversation_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_conversations (id, organization_id, title) VALUES ($1, $2, 'Ops')",
    )
    .bind(conversation_id)
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    let relevant_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_messages \
         (id, conversation_id, sender_id, organization_id, content) \
         VALUES ($1, $2, $3, $4, 'We should deploy the pipeline tonight')",
    )
    .bind(relevant_id)
    .bind(conversation_id)
    .bind(sender_id)
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO dawnplane_messages \
         (id, conversation_id, sender_id, organization_id, content) \
         VALUES ($1, $2, $3, $4, 'Lunch was good')",
    )
    .bind(Uuid::new_v4())
    .bind(conversation_id)
    .bind(sender_id)
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    let found: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM dawnplane_messages \
         WHERE conversation_id = $1 \
           AND content_tsv @@ websearch_to_tsquery('english', $2)",
    )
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
    sqlx::query(
        "INSERT INTO dawnplane_agent_sessions \
         (id, task_id, agent_id, status, organization_id, location) \
         VALUES ($1, $2, $3, $4, $5, '/workspace')",
    )
    .bind(session_id)
    .bind(task_id)
    .bind(agent_id)
    .bind(SessionStatus::Idle.as_str())
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    let run_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_agent_runs (id, agent_id, session_id, status, organization_id) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(run_id)
    .bind(agent_id)
    .bind(session_id)
    .bind(RunStatus::Queued.as_str())
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    let duplicate = sqlx::query(
        "INSERT INTO dawnplane_agent_runs (id, agent_id, session_id, status, organization_id) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(agent_id)
    .bind(session_id)
    .bind(RunStatus::Queued.as_str())
    .bind(organization_id)
    .execute(&pool)
    .await;
    assert!(matches!(&duplicate, Err(err) if is_unique_violation(err)));
    let other_agent = create_agent(&pool, organization_id).await;
    assert_foreign_key_violation(
        sqlx::query(
            "INSERT INTO dawnplane_agent_runs (id, agent_id, session_id, status, organization_id) \
             VALUES ($1, $2, $3, 'succeeded', $4)",
        )
        .bind(Uuid::new_v4())
        .bind(other_agent)
        .bind(session_id)
        .bind(organization_id)
        .execute(&pool)
        .await,
    );
    sqlx::query("UPDATE dawnplane_agent_runs SET status = $1 WHERE id = $2")
        .bind(RunStatus::Succeeded.as_str())
        .bind(run_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO dawnplane_agent_runs (id, agent_id, session_id, status, organization_id) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(agent_id)
    .bind(session_id)
    .bind(RunStatus::Queued.as_str())
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn task_can_be_inserted_with_server_status(pool: PgPool) {
    let task_id = create_task(&pool, create_organization(&pool).await).await;
    let status: String = sqlx::query_scalar("SELECT status FROM dawnplane_tasks WHERE id = $1")
        .bind(task_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, TaskStatus::Pending.as_str());
}

#[sqlx::test]
async fn parent_task_is_cleared_when_parent_deleted(pool: PgPool) {
    let organization_id = create_organization(&pool).await;
    let parent_id = create_task(&pool, organization_id).await;
    let conversation_id: Uuid =
        sqlx::query_scalar("SELECT conversation_id FROM dawnplane_tasks WHERE id = $1")
            .bind(parent_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let project_id: Uuid =
        sqlx::query_scalar("SELECT project_id FROM dawnplane_tasks WHERE id = $1")
            .bind(parent_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let creator_id = create_actor(&pool, ActorKind::Human).await;
    let child_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dawnplane_tasks \
         (id, project_id, conversation_id, parent_task_id, title, status, created_by_actor_id, organization_id) \
         VALUES ($1, $2, $3, $4, 'Child', $5, $6, $7)",
    )
    .bind(child_id)
    .bind(project_id)
    .bind(conversation_id)
    .bind(parent_id)
    .bind(TaskStatus::Pending.as_str())
    .bind(creator_id)
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM dawnplane_tasks WHERE id = $1")
        .bind(parent_id)
        .execute(&pool)
        .await
        .unwrap();
    let parent: Option<Uuid> =
        sqlx::query_scalar("SELECT parent_task_id FROM dawnplane_tasks WHERE id = $1")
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
    sqlx::query(
        "INSERT INTO dawnplane_users (id, actor_id, email, name) \
         VALUES ($1, $2, 'ada@example.com', 'Ada')",
    )
    .bind(user_id)
    .bind(user_actor_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO dawnplane_organization_users (organization_id, user_id, role) \
         VALUES ($1, $2, 'member')",
    )
    .bind(organization_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM dawnplane_organizations WHERE id = $1")
        .bind(organization_id)
        .execute(&pool)
        .await
        .unwrap();
    let organization_user_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM dawnplane_organization_users")
            .fetch_one(&pool)
            .await
            .unwrap();
    let user_count: i64 = sqlx::query_scalar("SELECT count(*) FROM dawnplane_users")
        .fetch_one(&pool)
        .await
        .unwrap();
    let actor_count: i64 = sqlx::query_scalar("SELECT count(*) FROM dawnplane_actors")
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
    sqlx::query(
        "INSERT INTO dawnplane_conversations (id, organization_id, title) VALUES ($1, $2, 'Temp')",
    )
    .bind(conversation_id)
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO dawnplane_messages (id, conversation_id, sender_id, organization_id, content) \
          VALUES ($1, $2, $3, $4, 'hello')",
    )
    .bind(Uuid::new_v4())
    .bind(conversation_id)
    .bind(sender_id)
    .bind(organization_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM dawnplane_conversations WHERE id = $1")
        .bind(conversation_id)
        .execute(&pool)
        .await
        .unwrap();
    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM dawnplane_messages")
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
        "UPDATE dawnplane_tasks SET conversation_id = (SELECT conversation_id FROM dawnplane_tasks WHERE id = $2) WHERE id = $1",
        "UPDATE dawnplane_tasks SET parent_task_id = $2 WHERE id = $1",
    ] {
        assert_foreign_key_violation(
            sqlx::query(query)
                .bind(task)
                .bind(foreign_task)
                .execute(&pool)
                .await,
        );
    }
    assert_foreign_key_violation(
        sqlx::query("UPDATE dawnplane_tasks SET assignee_agent_id = $2 WHERE id = $1")
            .bind(task)
            .bind(foreign_agent)
            .execute(&pool)
            .await,
    );
    assert_foreign_key_violation(
        sqlx::query(
            "INSERT INTO dawnplane_agent_sessions (id, organization_id, task_id, agent_id, status, location) \
             VALUES ($1, $2, $3, $4, 'idle', '/workspace')",
        )
        .bind(Uuid::new_v4()).bind(foreign_organization).bind(task).bind(foreign_agent)
        .execute(&pool).await,
    );
    let parent = Uuid::new_v4();
    let insert_message = "INSERT INTO dawnplane_messages (id, organization_id, conversation_id, sender_id, parent_message_id, content) \
         SELECT $1, organization_id, conversation_id, created_by_actor_id, $3, 'message' \
         FROM dawnplane_tasks WHERE id = $2";
    sqlx::query(insert_message)
        .bind(parent)
        .bind(task)
        .bind(None::<Uuid>)
        .execute(&pool)
        .await
        .unwrap();
    assert_foreign_key_violation(
        sqlx::query(insert_message)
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
