mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::MemoryCache;
use dawnplane::application::{ApplicationState, AuthenticationService};
use dawnplane::routes;
use http_body_util::BodyExt;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

fn state(pool: PgPool) -> ApplicationState {
    ApplicationState::new(
        pool,
        AuthenticationService::new("dawnplane-test-jwt-secret-at-least-32-bytes").unwrap(),
        Arc::new(MemoryCache::default()),
    )
}

fn lazy_pool() -> PgPool {
    PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(200))
        .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/dawnplane")
        .unwrap()
}

#[tokio::test]
async fn healthz_is_available_without_database() {
    let response = routes::router(state(lazy_pool()))
        .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], br#"{"status":"ok"}"#);
}

#[sqlx::test]
async fn readyz_checks_database(pool: PgPool) {
    let response = routes::router(state(pool))
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn readyz_is_unavailable_when_database_is_down() {
    let response = routes::router(state(lazy_pool()))
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}
