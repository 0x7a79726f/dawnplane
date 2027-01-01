mod agent_runtimes;
mod agents;
mod authentication;
mod error;
mod health;
mod mcp;
mod organizations;
mod projects;
mod rate_limit;
mod runs;
mod tasks;

use axum::Router;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::get;

use crate::application::ApplicationState;

use self::error::ApiError;
use crate::operations::ErrorCode;

pub fn router(state: ApplicationState) -> Router {
    let api = Router::new()
        .merge(authentication::router())
        .merge(agent_runtimes::router())
        .merge(agents::router())
        .merge(organizations::router())
        .merge(projects::router())
        .merge(tasks::router())
        .merge(runs::router())
        .merge(mcp::router())
        .layer(from_fn_with_state(state.clone(), rate_limit::rate_limit));
    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .merge(api)
        .fallback(route_not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(state)
}

async fn route_not_found() -> ApiError {
    ApiError::Client {
        status: StatusCode::NOT_FOUND,
        code: ErrorCode::RouteNotFound,
        message: Some("route not found".into()),
    }
}

async fn method_not_allowed() -> ApiError {
    ApiError::Client {
        status: StatusCode::METHOD_NOT_ALLOWED,
        code: ErrorCode::MethodNotAllowed,
        message: Some("method not allowed".into()),
    }
}
