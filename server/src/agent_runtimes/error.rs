use thiserror::Error;

use crate::models::ValidationError;
use crate::operations::ErrorCode;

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

impl AgentRuntimeError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Validation(error) => error.code(),
            Self::Unsupported(_) => ErrorCode::RuntimeUnsupported,
            Self::Upstream(_) => ErrorCode::RuntimeUpstreamError,
            Self::Rejected(_) => ErrorCode::RuntimeRejected,
            Self::ExecutionFailed(_) => ErrorCode::RuntimeExecutionFailed,
            Self::InvalidResponse(_) => ErrorCode::RuntimeInvalidResponse,
        }
    }
}
