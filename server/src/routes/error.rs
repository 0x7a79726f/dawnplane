use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::agent_runtimes::AgentRuntimeError;
use crate::operations::OperationError;

#[derive(Debug)]
pub enum ApiError {
    Operation(OperationError),
    ServiceUnavailable(sqlx::Error),
}

impl From<OperationError> for ApiError {
    fn from(error: OperationError) -> Self {
        Self::Operation(error)
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::ServiceUnavailable(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            ApiError::Operation(error) => {
                let status = match &error {
                    OperationError::Validation(_) => StatusCode::BAD_REQUEST,
                    OperationError::NotFound(_) => StatusCode::NOT_FOUND,
                    OperationError::Conflict(_) => StatusCode::CONFLICT,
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
                };
                (status, error.to_string())
            }
            ApiError::ServiceUnavailable(error) => {
                tracing::error!(error = %error, "service unavailable");
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "service unavailable".to_string(),
                )
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}
