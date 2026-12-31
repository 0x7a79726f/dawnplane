use std::sync::Arc;

use sqlx::PgPool;

use crate::agent_runtimes::AgentRuntimeRegistry;

#[derive(Clone)]
pub struct ApplicationState {
    pub pool: PgPool,
    pub agent_runtimes: Arc<AgentRuntimeRegistry>,
}

impl ApplicationState {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            agent_runtimes: Arc::new(AgentRuntimeRegistry::new()),
        }
    }
}
