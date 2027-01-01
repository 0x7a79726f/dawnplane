use std::time::Duration;

use apalis::prelude::{
    BackendExt, BoxDynError, Data, RetryAfterError, Strategy, TaskBuilder, WorkerBuilder,
    WorkerBuilderExt, WorkerContext,
};
use apalis_postgres::{Config, PostgresStorage, queries::push_tasks};
use sqlx::{PgConnection, PgPool};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::operations::{self, ProcessAgentRunError};

pub const AGENT_RUN_QUEUE: &str = "dawnplane.agent_runs";
const MAX_RUN_ATTEMPTS: usize = 5;
const WORKER_POLL_INTERVAL: Duration = Duration::from_secs(1);

pub async fn initialize(pool: &PgPool) -> Result<(), apalis_postgres::Error> {
    PostgresStorage::<()>::setup(pool).await
}

pub async fn enqueue_agent_run(
    connection: &mut PgConnection,
    run_id: Uuid,
) -> Result<(), apalis_postgres::Error> {
    let args = serde_json::to_vec(&run_id).map_err(apalis_postgres::Error::JsonError)?;
    let task = TaskBuilder::new(args)
        .max_attempts(MAX_RUN_ATTEMPTS)
        .build();
    push_tasks(&mut *connection, AGENT_RUN_QUEUE, vec![task]).await
}

pub struct AgentWorker {
    context: WorkerContext,
    task: JoinHandle<()>,
}

impl AgentWorker {
    pub async fn stop(self) {
        let _ = self.context.stop();
        let _ = self.task.await;
    }
}

pub fn spawn_agent_worker(state: ApplicationState) -> AgentWorker {
    let backend = PostgresStorage::<Uuid>::new(&state.pool)
        .with_config(Config::default().queue(AGENT_RUN_QUEUE).batch_size(1))
        .with_pubsub()
        .poll_with_strategy(Strategy::new().interval(WORKER_POLL_INTERVAL));
    let context = WorkerContext::new(&format!("dawnplane-agent-worker-{}", Uuid::new_v4()));
    let worker = WorkerBuilder::new(context.clone())
        .backend(backend)
        .data(state)
        .concurrency(4)
        .build(handle_agent_run);
    let task = tokio::spawn(async move {
        if let Err(error) = worker.run().await {
            tracing::error!(%error, "agent worker stopped");
        }
    });
    AgentWorker { context, task }
}

async fn handle_agent_run(run_id: Uuid, state: Data<ApplicationState>) -> Result<(), BoxDynError> {
    match operations::process_agent_run(&state.pool, &state.agent_runtimes, run_id).await {
        Ok(()) => Ok(()),
        Err(ProcessAgentRunError::RetryAfter { message, delay }) => {
            Err(RetryAfterError::new(message, delay).into())
        }
        Err(error) => Err(error.into()),
    }
}
