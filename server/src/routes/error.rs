use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::agent_runtimes::AgentRuntimeError;
use crate::application::CacheError;
use crate::operations::OperationError;

#[derive(Debug)]
pub enum ApiError {
    Operation(OperationError),
    ServiceUnavailable(String),
}

impl From<OperationError> for ApiError {
    fn from(error: OperationError) -> Self {
        Self::Operation(error)
    }
}

impl From<CacheError> for ApiError {
    fn from(error: CacheError) -> Self {
        Self::ServiceUnavailable(error.to_string())
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "service unavailable");
        Self::ServiceUnavailable(error.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            ApiError::Operation(error) => match error {
                OperationError::Cache(error) => {
                    tracing::error!(error = %error, "cache failed");
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "service unavailable".to_string(),
                    )
                }
                error => {
                    let status = match &error {
                        OperationError::Validation(_) => StatusCode::BAD_REQUEST,
                        OperationError::NotFound(_) => StatusCode::NOT_FOUND,
                        OperationError::Conflict(_) => StatusCode::CONFLICT,
                        OperationError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
                        OperationError::Forbidden(_) => StatusCode::FORBIDDEN,
                        OperationError::Internal => StatusCode::INTERNAL_SERVER_ERROR,
                        OperationError::Runtime(AgentRuntimeError::Validation(_)) => {
                            StatusCode::BAD_REQUEST
                        }
                        OperationError::Runtime(_) => StatusCode::BAD_GATEWAY,
                        OperationError::Database(error) => {
                            tracing::error!(error = %error, "request failed");
                            StatusCode::INTERNAL_SERVER_ERROR
                        }
                        OperationError::Scheduler(error) => {
                            tracing::error!(error = %error, "job queue failed");
                            StatusCode::INTERNAL_SERVER_ERROR
                        }
                        OperationError::Cache(_) => unreachable!(),
                    };
                    (status, error.to_string())
                }
            },
            ApiError::ServiceUnavailable(error) => {
                tracing::error!(%error, "service unavailable");
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "service unavailable".to_string(),
                )
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}
