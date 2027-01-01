use axum::http::StatusCode;
use serde::{Serialize, Serializer};
use serde_json::{Value, json};
use thiserror::Error;

use crate::agent_runtimes::AgentRuntimeError;
use crate::application::CacheError;
use crate::models::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    NotFound,
    InsufficientPermissions,
    ServiceUnavailable,
    InternalError,
    RouteNotFound,
    MethodNotAllowed,
    RateLimited,
    InvalidAccessToken,
    InvalidJson,
    UnsupportedMediaType,
    InvalidRequestBody,
    InvalidPathParameter,
    FieldRequired,
    FieldInvalid,
    TaskSelfDependency,
    RuntimeUnsupported,
    RuntimeUpstreamError,
    RuntimeRejected,
    RuntimeExecutionFailed,
    RuntimeInvalidResponse,
    EmailAlreadyExists,
    InvalidCredentials,
    AgentNameAlreadyExists,
    AgentRuntimeNameAlreadyExists,
    AgentRuntimeInUse,
    AgentAlreadyRunning,
    RunNotAwaitingReconciliation,
    RunChangedWhileRequeuing,
}

impl ErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::InsufficientPermissions => "insufficient_permissions",
            Self::ServiceUnavailable => "service_unavailable",
            Self::InternalError => "internal_error",
            Self::RouteNotFound => "route_not_found",
            Self::MethodNotAllowed => "method_not_allowed",
            Self::RateLimited => "rate_limited",
            Self::InvalidAccessToken => "invalid_access_token",
            Self::InvalidJson => "invalid_json",
            Self::UnsupportedMediaType => "unsupported_media_type",
            Self::InvalidRequestBody => "invalid_request_body",
            Self::InvalidPathParameter => "invalid_path_parameter",
            Self::FieldRequired => "field_required",
            Self::FieldInvalid => "field_invalid",
            Self::TaskSelfDependency => "task_self_dependency",
            Self::RuntimeUnsupported => "runtime_unsupported",
            Self::RuntimeUpstreamError => "runtime_upstream_error",
            Self::RuntimeRejected => "runtime_rejected",
            Self::RuntimeExecutionFailed => "runtime_execution_failed",
            Self::RuntimeInvalidResponse => "runtime_invalid_response",
            Self::EmailAlreadyExists => "email_already_exists",
            Self::InvalidCredentials => "invalid_credentials",
            Self::AgentNameAlreadyExists => "agent_name_already_exists",
            Self::AgentRuntimeNameAlreadyExists => "agent_runtime_name_already_exists",
            Self::AgentRuntimeInUse => "agent_runtime_in_use",
            Self::AgentAlreadyRunning => "agent_already_running",
            Self::RunNotAwaitingReconciliation => "run_not_awaiting_reconciliation",
            Self::RunChangedWhileRequeuing => "run_changed_while_requeuing",
        }
    }
}

impl Serialize for ErrorCode {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

pub trait ClientExposableError: std::error::Error + Send + Sync + 'static {
    fn status(&self) -> StatusCode;
    fn code(&self) -> ErrorCode;
    fn message(&self) -> Option<String>;
    fn data(&self) -> Value {
        Value::Null
    }
}

#[derive(Debug, Error)]
pub enum OperationError {
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("{message}")]
    Conflict {
        code: ErrorCode,
        message: &'static str,
    },
    #[error("{message}")]
    Unauthorized {
        code: ErrorCode,
        message: &'static str,
    },
    #[error("insufficient permissions")]
    Forbidden,
    #[error("internal server error")]
    Internal,
    #[error(transparent)]
    Runtime(#[from] AgentRuntimeError),
    #[error(transparent)]
    Scheduler(#[from] apalis_postgres::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Cache(#[from] CacheError),
}

impl ClientExposableError for OperationError {
    fn status(&self) -> StatusCode {
        match self {
            Self::Validation(_) | Self::Runtime(AgentRuntimeError::Validation(_)) => {
                StatusCode::BAD_REQUEST
            }
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict { .. } => StatusCode::CONFLICT,
            Self::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::Internal | Self::Database(_) | Self::Scheduler(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            Self::Runtime(_) => StatusCode::BAD_GATEWAY,
            Self::Cache(_) => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    fn code(&self) -> ErrorCode {
        match self {
            Self::Validation(error) => error.code(),
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Conflict { code, .. } | Self::Unauthorized { code, .. } => *code,
            Self::Forbidden => ErrorCode::InsufficientPermissions,
            Self::Internal | Self::Database(_) | Self::Scheduler(_) => ErrorCode::InternalError,
            Self::Runtime(error) => error.code(),
            Self::Cache(_) => ErrorCode::ServiceUnavailable,
        }
    }

    fn message(&self) -> Option<String> {
        match self {
            Self::Validation(error) | Self::Runtime(AgentRuntimeError::Validation(error)) => {
                Some(error.to_string())
            }
            Self::NotFound(resource) => Some(format!("{resource} not found")),
            Self::Conflict { message, .. } | Self::Unauthorized { message, .. } => {
                Some((*message).to_owned())
            }
            Self::Forbidden => Some("insufficient permissions".into()),
            Self::Internal
            | Self::Runtime(_)
            | Self::Scheduler(_)
            | Self::Database(_)
            | Self::Cache(_) => None,
        }
    }

    fn data(&self) -> Value {
        match self {
            Self::Validation(error) | Self::Runtime(AgentRuntimeError::Validation(error)) => {
                validation_data(error)
            }
            Self::NotFound(resource) => json!({ "resource": resource }),
            Self::Conflict { .. }
            | Self::Unauthorized { .. }
            | Self::Forbidden
            | Self::Internal
            | Self::Runtime(_)
            | Self::Scheduler(_)
            | Self::Database(_)
            | Self::Cache(_) => Value::Null,
        }
    }
}

fn validation_data(error: &ValidationError) -> Value {
    error
        .field()
        .map(|field| json!({ "field": field }))
        .unwrap_or(Value::Null)
}

pub(crate) fn is_unique_violation(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .is_some_and(|db| db.is_unique_violation())
}
