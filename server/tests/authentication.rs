mod common;

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{MemoryCache, decode_body};
use dawnplane::application::{ApplicationState, AuthenticationService, Cache, hash_refresh_token};
use dawnplane::infrastructure::postgres::schema::{columns::*, tables::*};
use dawnplane::models::{ActorKind, OrganizationRole};
use dawnplane::routes;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const TEST_JWT_SECRET: &str = "dawnplane-test-jwt-secret-at-least-32-bytes";

fn application(pool: &PgPool) -> Router {
    routes::router(ApplicationState::new(
        pool.clone(),
        AuthenticationService::new(TEST_JWT_SECRET).unwrap(),
        Arc::new(MemoryCache::default()),
    ))
}

async fn request(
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

fn shared_state(pool: &PgPool, cache: Arc<MemoryCache>) -> ApplicationState {
    ApplicationState::new(
        pool.clone(),
        AuthenticationService::new(TEST_JWT_SECRET).unwrap(),
        cache,
    )
}

async fn request_state(
    state: &ApplicationState,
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
    let response = routes::router(state.clone())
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

async fn signup(pool: &PgPool, email: &str) -> Value {
    let (status, session) = request(
        pool,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Ada",
            "email": email,
            "password": "correct horse battery staple"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    session
}

fn access_token(session: &Value) -> &str {
    session["access_token"].as_str().unwrap()
}

fn refresh_token(session: &Value) -> &str {
    session["refresh_token"].as_str().unwrap()
}

#[sqlx::test]
async fn signup_creates_identity_and_returns_usable_session(pool: PgPool) {
    let (status, session) = request(
        &pool,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": " Ada ",
            "email": " Ada@Example.com ",
            "password": "correct horse battery staple"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(session["user"]["name"], "Ada");
    assert_eq!(session["user"]["email"], "ada@example.com");
    assert!(session["user"].get("password").is_none());
    assert!(session["user"].get("password_hash").is_none());
    assert_eq!(session["token_type"], "Bearer");
    assert_eq!(session["expires_in"], 900);

    let user_id = uuid::Uuid::parse_str(session["user"]["id"].as_str().unwrap()).unwrap();
    let actor_id = uuid::Uuid::parse_str(session["user"]["actor_id"].as_str().unwrap()).unwrap();
    let sql = format!("SELECT {KIND} FROM {ACTORS} WHERE {ID} = $1");
    let actor_kind: ActorKind = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(actor_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(actor_kind, ActorKind::Human);
    let sql = format!("SELECT {PASSWORD_HASH} FROM {USER_CREDENTIALS} WHERE {USER_ID} = $1");
    let password_hash: String = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(password_hash.starts_with("$argon2id$"));
    assert_ne!(password_hash, "correct horse battery staple");
    let sql = format!("SELECT {TOKEN_HASH} FROM {REFRESH_TOKENS} WHERE {USER_ID} = $1");
    let stored_hash: String = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored_hash, hash_refresh_token(refresh_token(&session)));
    assert_ne!(stored_hash, refresh_token(&session));

    let (status, me) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&session)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["id"], session["user"]["id"]);
    let (status, _) = request(&pool, Method::GET, "/api/authentication/me", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some("not-a-jwt"),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, duplicate) = request(
        &pool,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Ada Again",
            "email": "ADA@example.com",
            "password": "another long password"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(duplicate["success"], false);
    assert_eq!(duplicate["errors"][0]["code"], "email_already_exists");
    assert_eq!(duplicate["errors"][0]["data"], Value::Null);
}

#[sqlx::test]
async fn signup_validates_email_and_password(pool: PgPool) {
    for (email, password) in [
        ("not-an-email", "correct horse battery staple"),
        ("ada@example.com", "short"),
    ] {
        let (status, _) = request(
            &pool,
            Method::POST,
            "/api/authentication/signup",
            Some(json!({ "name": "Ada", "email": email, "password": password })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let sql = format!("SELECT count(*) FROM {USERS}");
    let users: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 0);
}

#[sqlx::test]
async fn signin_rejects_bad_credentials_and_issues_session(pool: PgPool) {
    let created = signup(&pool, "ada@example.com").await;
    let (status, wrong_password) = request(
        &pool,
        Method::POST,
        "/api/authentication/login",
        Some(json!({ "email": "ada@example.com", "password": "wrong password" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, unknown_user) = request(
        &pool,
        Method::POST,
        "/api/authentication/login",
        Some(json!({ "email": "nobody@example.com", "password": "wrong password" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        wrong_password["errors"][0]["code"],
        unknown_user["errors"][0]["code"]
    );
    assert_eq!(wrong_password["errors"][0]["code"], "invalid_credentials");

    let (status, signed_in) = request(
        &pool,
        Method::POST,
        "/api/authentication/login",
        Some(json!({
            "email": " ADA@example.com ",
            "password": "correct horse battery staple"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(signed_in["user"]["id"], created["user"]["id"]);
    assert_ne!(access_token(&signed_in), access_token(&created));
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&signed_in)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn refresh_rotates_tokens_and_revokes_reused_sessions(pool: PgPool) {
    let first = signup(&pool, "ada@example.com").await;
    let (status, second) = request(
        &pool,
        Method::POST,
        "/api/authentication/refresh",
        Some(json!({ "refresh_token": refresh_token(&first) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(refresh_token(&second), refresh_token(&first));
    assert_ne!(access_token(&second), access_token(&first));
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&first)),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&second)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = request(
        &pool,
        Method::POST,
        "/api/authentication/refresh",
        Some(json!({ "refresh_token": refresh_token(&first) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request(
        &pool,
        Method::POST,
        "/api/authentication/refresh",
        Some(json!({ "refresh_token": refresh_token(&second) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&second)),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn web_query_stores_refresh_token_in_http_cookie(pool: PgPool) {
    let response = application(&pool)
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/authentication/signup?web=true")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "Ada",
                        "email": "ada@example.com",
                        "password": "correct horse battery staple"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let set_cookie = response
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/api/authentication"));
    let cookie = set_cookie.split(';').next().unwrap().to_owned();
    let session = decode_body(
        Some("application/json"),
        &response.into_body().collect().await.unwrap().to_bytes(),
    );
    assert!(session.get("refresh_token").is_none());

    let http_request = Request::builder()
        .method(Method::POST)
        .uri("/api/authentication/refresh?web=true")
        .header("content-type", "application/json")
        .header("cookie", &cookie)
        .body(Body::from("{}"))
        .unwrap();
    let response = application(&pool).oneshot(http_request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let rotated_cookie = response
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    assert_ne!(rotated_cookie, cookie);
    let tokens = decode_body(
        Some("application/json"),
        &response.into_body().collect().await.unwrap().to_bytes(),
    );
    assert!(tokens.get("refresh_token").is_none());
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(tokens["access_token"].as_str().unwrap()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let http_request = Request::builder()
        .method(Method::POST)
        .uri("/api/authentication/logout?web=true")
        .header("content-type", "application/json")
        .header("cookie", &rotated_cookie)
        .body(Body::from("{}"))
        .unwrap();
    let response = application(&pool).oneshot(http_request).await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let cleared = response
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(cleared.contains("Max-Age=0"));

    let http_request = Request::builder()
        .method(Method::POST)
        .uri("/api/authentication/refresh?web=true")
        .header("content-type", "application/json")
        .header("cookie", &rotated_cookie)
        .body(Body::from("{}"))
        .unwrap();
    let response = application(&pool).oneshot(http_request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let response = application(&pool)
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/authentication/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "ada@example.com",
                        "password": "correct horse battery staple"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(response.headers().get("set-cookie").is_none());
    let session = decode_body(
        Some("application/json"),
        &response.into_body().collect().await.unwrap().to_bytes(),
    );
    assert!(session["refresh_token"].is_string());
}

#[sqlx::test]
async fn access_tokens_reject_bad_signatures_and_expiry(pool: PgPool) {
    let session = signup(&pool, "ada@example.com").await;
    let user_id = uuid::Uuid::parse_str(session["user"]["id"].as_str().unwrap()).unwrap();
    let sql = format!("SELECT {ID} FROM {REFRESH_TOKENS} WHERE {USER_ID} = $1");
    let session_id: uuid::Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let claims = json!({
        "sub": user_id,
        "sid": session_id,
        "iat": now,
        "exp": now + 600
    });
    let forged = jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(b"another-secret-that-is-long-enough-here")
            .unwrap(),
    )
    .unwrap();
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(&forged),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let expired = jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &json!({
            "sub": user_id,
            "sid": session_id,
            "iat": now - 1200,
            "exp": now - 1
        }),
        &jsonwebtoken::EncodingKey::from_secret(TEST_JWT_SECRET.as_bytes()).unwrap(),
    )
    .unwrap();
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(&expired),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn cookie_refresh_and_logout_accept_empty_requests(pool: PgPool) {
    let response = application(&pool)
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/authentication/signup?web=true")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "Ada",
                        "email": "ada@example.com",
                        "password": "correct horse battery staple"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let cookie = response
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();

    let response = application(&pool)
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/authentication/refresh?web=true")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let rotated_cookie = response
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    assert_ne!(rotated_cookie, cookie);

    let response = application(&pool)
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/authentication/logout?web=true")
                .header("cookie", &rotated_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(
        response
            .headers()
            .get("set-cookie")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );

    let response = application(&pool)
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/authentication/refresh?web=true")
                .header("cookie", &rotated_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(
        response
            .headers()
            .get("set-cookie")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
}

#[sqlx::test]
async fn logout_and_expiry_revoke_sessions(pool: PgPool) {
    let session = signup(&pool, "ada@example.com").await;
    let (status, _) = request(
        &pool,
        Method::POST,
        "/api/authentication/logout",
        Some(json!({ "refresh_token": refresh_token(&session) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = request(
        &pool,
        Method::POST,
        "/api/authentication/refresh",
        Some(json!({ "refresh_token": refresh_token(&session) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&session)),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let expired = signup(&pool, "grace@example.com").await;
    let sql = format!("UPDATE {REFRESH_TOKENS} SET {EXPIRES_AT} = now() - interval '1 second'");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = request(
        &pool,
        Method::POST,
        "/api/authentication/refresh",
        Some(json!({ "refresh_token": refresh_token(&expired) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request(
        &pool,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&expired)),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn organization_creation_requires_authentication_and_assigns_admin(pool: PgPool) {
    let (status, _) = request(
        &pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Acme" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let sql = format!("SELECT count(*) FROM {ORGANIZATIONS}");
    let organizations: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(organizations, 0);

    let session = signup(&pool, "ada@example.com").await;
    let (status, organization) = request(
        &pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Acme" })),
        Some(access_token(&session)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(organization["name"], "Acme");
    let organization_id = uuid::Uuid::parse_str(organization["id"].as_str().unwrap()).unwrap();
    let user_id = uuid::Uuid::parse_str(session["user"]["id"].as_str().unwrap()).unwrap();
    let sql = format!(
        "SELECT {ROLE} FROM {ORGANIZATION_USERS} \
         WHERE {ORGANIZATION_ID} = $1 AND {USER_ID} = $2"
    );
    let role: OrganizationRole = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(organization_id)
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(role, OrganizationRole::Admin);
}

#[sqlx::test]
async fn session_cache_is_used_and_invalidated(pool: PgPool) {
    let cache = Arc::new(MemoryCache::default());
    let state = shared_state(&pool, cache.clone());
    let (status, session) = request_state(
        &state,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Ada",
            "email": "ada@example.com",
            "password": "correct horse battery staple"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let user_id = uuid::Uuid::parse_str(session["user"]["id"].as_str().unwrap()).unwrap();
    let sql = format!("SELECT {ID} FROM {REFRESH_TOKENS} WHERE {USER_ID} = $1");
    let session_id: uuid::Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let token = access_token(&session);
    let (status, _) = request_state(
        &state,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_key = format!("dawnplane:session:{session_id}");
    assert!(cache.get(&session_key).await.unwrap().is_some());
    assert!(
        cache
            .get(&format!("dawnplane:user_generation:{user_id}"))
            .await
            .unwrap()
            .is_some()
    );
    let (status, _) = request_state(
        &state,
        Method::POST,
        "/api/authentication/logout",
        Some(json!({ "refresh_token": refresh_token(&session) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(cache.get(&session_key).await.unwrap().is_none());
    let (status, _) = request_state(
        &state,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, second) = request_state(
        &state,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Grace",
            "email": "grace@example.com",
            "password": "correct horse battery staple"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = request_state(
        &state,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(access_token(&second)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, rotated) = request_state(
        &state,
        Method::POST,
        "/api/authentication/refresh",
        Some(json!({ "refresh_token": refresh_token(&second) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rotated_token = access_token(&rotated).to_owned();
    let (status, _) = request_state(
        &state,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(&rotated_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request_state(
        &state,
        Method::POST,
        "/api/authentication/refresh",
        Some(json!({ "refresh_token": refresh_token(&second) })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request_state(
        &state,
        Method::GET,
        "/api/authentication/me",
        None,
        Some(&rotated_token),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn auth_endpoints_are_rate_limited(pool: PgPool) {
    let cache = Arc::new(MemoryCache::default());
    let state = shared_state(&pool, cache);
    let mut limited = false;
    for _ in 0..25 {
        let response = routes::router(state.clone())
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/authentication/logout")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"refresh_token":""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            assert!(response.headers().contains_key("retry-after"));
            limited = true;
            break;
        }
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
    assert!(limited, "expected rate limit to trigger");
}

#[sqlx::test]
async fn member_permissions_are_enforced(pool: PgPool) {
    let cache = Arc::new(MemoryCache::default());
    let state = shared_state(&pool, cache.clone());
    let (status, owner_session) = request_state(
        &state,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Owner",
            "email": "owner@example.com",
            "password": "correct horse battery staple"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let owner_token = access_token(&owner_session).to_owned();
    let (status, organization) = request_state(
        &state,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": "Acme" })),
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let organization_id = organization["id"].as_str().unwrap().to_owned();
    let (status, _) = request_state(
        &state,
        Method::POST,
        &format!("/api/organizations/{organization_id}/members"),
        Some(json!({
            "role": 2,
            "email": "owner2@example.com",
            "name": "Owner Two"
        })),
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, member) = request_state(
        &state,
        Method::POST,
        &format!("/api/organizations/{organization_id}/members"),
        Some(json!({
            "role": 0,
            "email": "member@example.com",
            "name": "Member"
        })),
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let member_id = uuid::Uuid::parse_str(member["id"].as_str().unwrap()).unwrap();
    let member_session = uuid::Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {REFRESH_TOKENS} ({ID}, {USER_ID}, {TOKEN_HASH}, {EXPIRES_AT}) \
         VALUES ($1, $2, $3, now() + interval '1 day')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(member_session)
        .bind(member_id)
        .bind(format!("member-{member_session}"))
        .execute(&pool)
        .await
        .unwrap();
    let member_token = AuthenticationService::new(TEST_JWT_SECRET)
        .unwrap()
        .issue_access_token(member_id, member_session)
        .unwrap();
    let (status, _) = request_state(
        &state,
        Method::GET,
        &format!("/api/organizations/{organization_id}"),
        None,
        Some(&member_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        cache
            .get(&format!("dawnplane:org_role:{organization_id}:{member_id}"))
            .await
            .unwrap()
            .is_some()
    );
    let (status, _) = request_state(
        &state,
        Method::DELETE,
        &format!("/api/organizations/{organization_id}"),
        None,
        Some(&member_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = request_state(
        &state,
        Method::POST,
        &format!("/api/organizations/{organization_id}/members"),
        Some(json!({
            "role": 0,
            "email": "another@example.com",
            "name": "Another"
        })),
        Some(&member_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = request_state(
        &state,
        Method::GET,
        &format!("/api/organizations/{organization_id}/members"),
        None,
        Some(&member_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request_state(
        &state,
        Method::DELETE,
        &format!("/api/organizations/{organization_id}"),
        None,
        Some(&owner_token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}
