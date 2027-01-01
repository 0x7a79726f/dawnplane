mod common;

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{MemoryCache, decode_body};
use dawnplane::application::{ApplicationState, AuthenticationService};
use dawnplane::infrastructure::postgres::schema::{columns::*, tables::*};
use dawnplane::models::OrganizationRole;
use dawnplane::routes;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

fn application(pool: &PgPool) -> Router {
    routes::router(ApplicationState::new(
        pool.clone(),
        AuthenticationService::new("dawnplane-test-jwt-secret-at-least-32-bytes").unwrap(),
        Arc::new(MemoryCache::default()),
    ))
}

async fn request_with_token(
    pool: &PgPool,
    method: Method,
    uri: &str,
    body: Option<Value>,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let body = match body {
        Some(body) => {
            builder = builder.header("content-type", "application/json");
            Body::from(serde_json::to_vec(&body).unwrap())
        }
        None => Body::empty(),
    };
    let response = application(pool)
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = decode_body(content_type.as_deref(), &bytes);
    (status, value)
}

async fn request(
    pool: &PgPool,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    request_with_token(pool, method, uri, body, None).await
}

async fn signup(pool: &PgPool, email: &str) -> Value {
    let (status, session) = request(
        pool,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Owner",
            "email": email,
            "password": "correct horse battery staple"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    session
}

#[sqlx::test]
async fn agent_runtime_config_is_separate_from_agent_config(pool: PgPool) {
    let session = signup(&pool, "owner@example.com").await;
    let token = session["access_token"].as_str().unwrap();
    let (status, organization) = request_with_token(
        &pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Org" })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let organization_id = organization["id"].as_str().unwrap().to_owned();
    let (status, error) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/agent-runtimes"),
        Some(json!({
            "name": "Invalid",
            "kind": "opencode",
            "config": { "agent": "build" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["errors"][0]["code"], "field_invalid");
    assert_eq!(
        error["errors"][0]["data"]["field"],
        "opencode runtime config"
    );
    assert!(
        error["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("base_url")
    );
    let (status, runtime) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/agent-runtimes"),
        Some(json!({
            "name": "Team OpenCode",
            "kind": "opencode",
            "config": { "base_url": "http://127.0.0.1:4096" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let runtime_id = runtime["id"].as_str().unwrap();
    let (status, error) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/agents"),
        Some(json!({
            "name": "invalid-coder",
            "agent_runtime_id": runtime_id,
            "config": { "base_url": "http://127.0.0.1:4096" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["errors"][0]["code"], "field_invalid");
    assert_eq!(error["errors"][0]["data"]["field"], "opencode agent config");
    assert!(
        error["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("unknown field")
    );
    let (status, agent) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/agents"),
        Some(json!({
            "name": "coder",
            "agent_runtime_id": runtime_id,
            "config": { "agent": "build" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(agent["agent_runtime_id"], runtime_id);
    assert!(agent.get("runtime").is_none());
    assert_eq!(agent["config"]["agent"], "build");
}

#[sqlx::test]
async fn user_belongs_to_organization(pool: PgPool) {
    let (status, owner_session) = request(
        &pool,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Owner",
            "email": "owner@example.com",
            "password": "correct horse battery staple"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let owner_token = owner_session["access_token"].as_str().unwrap().to_owned();
    let (status, organization) = request_with_token(
        &pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Acme" })),
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let owner_id = owner_session["user"]["id"].as_str().unwrap();
    let sql = format!(
        "SELECT {ROLE} FROM {ORGANIZATION_USERS} \
         WHERE {ORGANIZATION_ID} = $1 AND {USER_ID} = $2"
    );
    let owner_role: OrganizationRole = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(uuid::Uuid::parse_str(organization["id"].as_str().unwrap()).unwrap())
        .bind(uuid::Uuid::parse_str(owner_id).unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(owner_role, OrganizationRole::Admin);
    let organization_id = organization["id"].as_str().unwrap();
    let (status, fetched_organization) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}"),
        None,
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched_organization["name"], "Acme");
    let (status, user) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/members"),
        Some(json!({
            "role": 0,
            "email": "ada@example.com",
            "name": "Ada"
        })),
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(user["actor_id"].is_string());
    let user_id = user["id"].as_str().unwrap();
    let sql = format!("SELECT {ROLE} FROM {ORGANIZATION_USERS} WHERE {USER_ID} = $1");
    let role: OrganizationRole = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(uuid::Uuid::parse_str(user_id).unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(role, OrganizationRole::Member);
    let (status, fetched) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/members/{user_id}"),
        None,
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched["email"], "ada@example.com");
    let (status, organization_users) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/members"),
        None,
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(organization_users.as_array().unwrap().len(), 2);
    let (status, second_organization) = request_with_token(
        &pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Other" })),
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let second_organization_id = second_organization["id"].as_str().unwrap();
    let (status, error) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{second_organization_id}/members"),
        Some(json!({
            "role": 0,
            "email": "ada@example.com",
            "name": "Ada Duplicate"
        })),
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error["errors"][0]["code"], "email_already_exists");
}
