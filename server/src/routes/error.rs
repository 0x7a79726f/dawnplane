use std::fmt;

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection};
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::application::CacheError;
use crate::operations::{ClientExposableError, ErrorCode, OperationError};

#[derive(Debug)]
pub enum ApiError {
    Operation(OperationError),
    ServiceUnavailable(String),
    Client {
        status: StatusCode,
        code: ErrorCode,
        message: Option<String>,
    },
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Operation(error) => error.fmt(f),
            Self::ServiceUnavailable(error) => write!(f, "{error}"),
            Self::Client { code, message, .. } => {
                write!(f, "{}", message.as_deref().unwrap_or(code.as_str()))
            }
        }
    }
}

impl std::error::Error for ApiError {}

impl ClientExposableError for ApiError {
    fn status(&self) -> StatusCode {
        match self {
            Self::Operation(error) => error.status(),
            Self::ServiceUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Client { status, .. } => *status,
        }
    }

    fn code(&self) -> ErrorCode {
        match self {
            Self::Operation(error) => error.code(),
            Self::ServiceUnavailable(_) => ErrorCode::ServiceUnavailable,
            Self::Client { code, .. } => *code,
        }
    }

    fn message(&self) -> Option<String> {
        match self {
            Self::Operation(error) => error.message(),
            Self::ServiceUnavailable(_) => None,
            Self::Client { message, .. } => message.clone(),
        }
    }

    fn data(&self) -> Value {
        match self {
            Self::Operation(error) => error.data(),
            Self::ServiceUnavailable(_) | Self::Client { .. } => Value::Null,
        }
    }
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

#[derive(Debug, Serialize)]
pub(super) struct ErrorItem {
    pub code: ErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub data: Value,
}

#[derive(Serialize)]
struct ErrorResponse {
    success: bool,
    errors: Vec<ErrorItem>,
}

#[derive(Serialize)]
pub(super) struct Success<T> {
    success: bool,
    data: T,
}

pub(super) type ApiSuccess<T> = Json<Success<T>>;

pub(super) fn ok<T: Serialize>(data: T) -> ApiSuccess<T> {
    Json(Success {
        success: true,
        data,
    })
}

pub(super) fn error_response(
    status: StatusCode,
    code: ErrorCode,
    message: Option<String>,
    data: Value,
) -> Response {
    (
        status,
        Json(ErrorResponse {
            success: false,
            errors: vec![ErrorItem {
                code,
                message,
                data,
            }],
        }),
    )
        .into_response()
}

pub(super) fn operation_error_item<E: ClientExposableError>(error: E) -> ErrorItem {
    client_error_response(error).1
}

fn client_error_response<E: ClientExposableError>(error: E) -> (StatusCode, ErrorItem) {
    let status = error.status();
    if status.is_server_error() {
        tracing::error!(%error, "operation failed");
    }
    (
        status,
        ErrorItem {
            code: error.code(),
            message: error.message(),
            data: error.data(),
        },
    )
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, item) = client_error_response(self);
        (
            status,
            Json(ErrorResponse {
                success: false,
                errors: vec![item],
            }),
        )
            .into_response()
    }
}

pub(super) struct ApiJson<T>(pub T);

impl<T, S> FromRequest<S> for ApiJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(request, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(json_rejection(rejection)),
        }
    }
}

pub(super) struct OptionalApiJson<T>(pub T);

impl<T, S> FromRequest<S> for OptionalApiJson<T>
where
    T: DeserializeOwned + Default,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let (parts, body) = request.into_parts();
        let bytes = axum::body::to_bytes(body, 2 * 1024 * 1024)
            .await
            .map_err(|error| ApiError::Client {
                status: StatusCode::BAD_REQUEST,
                code: ErrorCode::InvalidRequestBody,
                message: Some(error.to_string()),
            })?;
        if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
            return Ok(Self(T::default()));
        }
        let request = Request::from_parts(parts, axum::body::Body::from(bytes));
        match Json::<T>::from_request(request, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(json_rejection(rejection)),
        }
    }
}

fn json_rejection(rejection: JsonRejection) -> ApiError {
    let code = match &rejection {
        JsonRejection::JsonSyntaxError(_) => ErrorCode::InvalidJson,
        JsonRejection::MissingJsonContentType(_) => ErrorCode::UnsupportedMediaType,
        _ => ErrorCode::InvalidRequestBody,
    };
    ApiError::Client {
        status: rejection.status(),
        code,
        message: Some(rejection.body_text()),
    }
}

pub(super) struct ApiPath<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiPath<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match axum::extract::Path::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Path(value)) => Ok(Self(value)),
            Err(rejection) => {
                let code = match &rejection {
                    PathRejection::FailedToDeserializePathParams(_) => {
                        ErrorCode::InvalidPathParameter
                    }
                    _ => ErrorCode::InternalError,
                };
                Err(ApiError::Client {
                    status: rejection.status(),
                    code,
                    message: Some(rejection.body_text()),
                })
            }
        }
    }
}
