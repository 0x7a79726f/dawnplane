mod agents;
mod error;
mod health;
mod organizations;
mod runs;
mod users;

use axum::Router;
use axum::routing::get;

use crate::application::ApplicationState;

pub fn router(state: ApplicationState) -> Router {
    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .merge(agents::router())
        .merge(organizations::router())
        .merge(users::router())
        .merge(runs::router())
        .with_state(state)
}
