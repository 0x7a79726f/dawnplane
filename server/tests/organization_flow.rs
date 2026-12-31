use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use dawnplane::application::ApplicationState;
use dawnplane::routes;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn request(
    pool: &PgPool,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(body) => {
            builder = builder.header("content-type", "application/json");
            Body::from(serde_json::to_vec(&body).unwrap())
        }
        None => Body::empty(),
    };
    let response: Router = routes::router(ApplicationState::new(pool.clone()));
    let response = response.oneshot(builder.body(body).unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

#[sqlx::test]
async fn user_belongs_to_organization(pool: PgPool) {
    let (status, organization) = request(
        &pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Acme" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let organization_id = organization["id"].as_str().unwrap();
    let (status, fetched_organization) = request(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched_organization["name"], "Acme");
    let (status, user) = request(
        &pool,
        Method::POST,
        "/api/users",
        Some(json!({
            "organization_id": organization_id,
            "role": "member",
            "email": "ada@example.com",
            "name": "Ada"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(user["actor_id"].is_string());
    let user_id = user["id"].as_str().unwrap();
    let role: String =
        sqlx::query_scalar("SELECT role FROM dawnplane_organization_users WHERE user_id = $1")
            .bind(uuid::Uuid::parse_str(user_id).unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(role, "member");
    let (status, fetched) =
        request(&pool, Method::GET, &format!("/api/users/{user_id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched["email"], "ada@example.com");
    let (status, organization_users) = request(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/users"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(organization_users.as_array().unwrap().len(), 1);
    let (status, second_organization) = request(
        &pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Other" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let second_organization_id = second_organization["id"].as_str().unwrap();
    let (status, error) = request(
        &pool,
        Method::POST,
        "/api/users",
        Some(json!({
            "organization_id": second_organization_id,
            "role": "member",
            "email": "ada@example.com",
            "name": "Ada Duplicate"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        error["error"]
            .as_str()
            .unwrap()
            .contains("email already exists")
    );
}
