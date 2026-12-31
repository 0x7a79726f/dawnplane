use thiserror::Error;

use crate::models::ValidationError;

#[derive(Debug, Error)]
pub enum AgentRuntimeError {
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("unsupported runtime {0:?}")]
    Unsupported(String),
    #[error("upstream error: {0}")]
    Upstream(String),
    #[error("upstream rejected the request: {0}")]
    Rejected(String),
    #[error("upstream run failed: {0}")]
    ExecutionFailed(String),
    #[error("invalid runtime response: {0}")]
    InvalidResponse(String),
}
