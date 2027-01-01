mod agent_runtimes;
mod agents;
mod authentication;
mod error;
mod health;
mod organizations;
mod rate_limit;
mod runs;
mod users;

use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::routing::get;

use crate::application::ApplicationState;

pub fn router(state: ApplicationState) -> Router {
    let api = Router::new()
        .merge(authentication::router())
        .merge(agent_runtimes::router())
        .merge(agents::router())
        .merge(organizations::router())
        .merge(users::router())
        .merge(runs::router())
        .layer(from_fn_with_state(state.clone(), rate_limit::rate_limit));
    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .merge(api)
        .with_state(state)
}
