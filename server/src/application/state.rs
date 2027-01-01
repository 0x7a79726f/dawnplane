use std::sync::Arc;

use sqlx::PgPool;

use crate::agent_runtimes::AgentRuntimeRegistry;
use crate::application::{AuthenticationService, AuthorizationService, Cache};

#[derive(Clone)]
pub struct ApplicationState {
    pub pool: PgPool,
    pub cache: Arc<dyn Cache>,
    pub authorization: Arc<AuthorizationService>,
    pub agent_runtimes: Arc<AgentRuntimeRegistry>,
    pub authentication: Arc<AuthenticationService>,
}

impl ApplicationState {
    pub fn new(pool: PgPool, authentication: AuthenticationService, cache: Arc<dyn Cache>) -> Self {
        let authorization = Arc::new(AuthorizationService::new(pool.clone(), cache.clone()));
        Self {
            pool,
            cache,
            authorization,
            agent_runtimes: Arc::new(AgentRuntimeRegistry::new()),
            authentication: Arc::new(authentication),
        }
    }
}
