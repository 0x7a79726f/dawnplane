mod common;

use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode};
use common::{MemoryCache, decode_body};
use dawnplane::application::{ApplicationState, AuthenticationService};
use dawnplane::infrastructure::apalis;
use dawnplane::infrastructure::postgres::{
    organization_users,
    schema::{columns::*, tables::*},
};
use dawnplane::models::OrganizationRole;
use dawnplane::routes;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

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

async fn signup(pool: &PgPool, email: &str) -> Value {
    let (status, session) = request_with_token(
        pool,
        Method::POST,
        "/api/authentication/signup",
        Some(json!({
            "name": "Owner",
            "email": email,
            "password": "correct horse battery staple"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    session
}

async fn create_organization(pool: &PgPool, token: &str, name: &str) -> Value {
    let (status, organization) = request_with_token(
        pool,
        Method::POST,
        "/api/organizations",
        Some(json!({ "name": name })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    organization
}

#[sqlx::test]
async fn organization_member_project_and_task_crud_flow(pool: PgPool) {
    let session = signup(&pool, "owner@example.com").await;
    let token = session["access_token"].as_str().unwrap();
    let owner_id = session["user"]["id"].as_str().unwrap();
    let (status, organizations) =
        request_with_token(&pool, Method::GET, "/api/organizations", None, Some(token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(organizations, json!([]));
    let organization = create_organization(&pool, token, "Acme").await;
    let organization_id = organization["id"].as_str().unwrap();
    let (status, organizations) =
        request_with_token(&pool, Method::GET, "/api/organizations", None, Some(token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(organizations.as_array().unwrap().len(), 1);
    let (status, updated) = request_with_token(
        &pool,
        Method::PATCH,
        &format!("/api/organizations/{organization_id}"),
        Some(json!({ "name": "Acme Labs" })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Acme Labs");
    let (status, member) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/members"),
        Some(json!({
            "role": OrganizationRole::Member.as_i32(),
            "email": "ada@example.com",
            "name": "Ada"
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(member["role"], OrganizationRole::Member.as_i32());
    assert_eq!(member["email"], "ada@example.com");
    assert_eq!(member["organization_id"], organization_id);
    let member_id = member["id"].as_str().unwrap();
    let (status, members) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/members"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(members.as_array().unwrap().len(), 2);
    assert!(
        members
            .as_array()
            .unwrap()
            .iter()
            .any(|member| member["id"] == member_id && member["role"] == 0)
    );
    assert!(members.as_array().unwrap().iter().any(|member| {
        member["id"] == owner_id && member["role"] == OrganizationRole::Admin.as_i32()
    }));
    let (status, error) = request_with_token(
        &pool,
        Method::PATCH,
        &format!("/api/organizations/{organization_id}/members/{member_id}"),
        Some(json!({ "role": OrganizationRole::Owner.as_i32() })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error["errors"][0]["code"], "insufficient_permissions");
    let (status, updated_member) = request_with_token(
        &pool,
        Method::PATCH,
        &format!("/api/organizations/{organization_id}/members/{member_id}"),
        Some(json!({ "role": OrganizationRole::Admin.as_i32() })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_member["role"], OrganizationRole::Admin.as_i32());
    let sql = format!(
        "SELECT {ROLE} FROM {ORGANIZATION_USERS} \
         WHERE {ORGANIZATION_ID} = $1 AND {USER_ID} = $2"
    );
    let role: OrganizationRole = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(uuid::Uuid::parse_str(organization_id).unwrap())
        .bind(uuid::Uuid::parse_str(member_id).unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(role, OrganizationRole::Admin);
    let (status, fetched_member) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/members/{member_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched_member["email"], "ada@example.com");
    assert_eq!(fetched_member["role"], OrganizationRole::Admin.as_i32());
    let (status, _) = request_with_token(
        &pool,
        Method::DELETE,
        &format!("/api/organizations/{organization_id}/members/{member_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/members/{member_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, project) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/projects"),
        Some(json!({
            "name": "Workspace",
            "location": "/workspace"
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let project_id = project["id"].as_str().unwrap();
    let (status, projects) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/projects"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(projects.as_array().unwrap().len(), 1);
    let (status, updated_project) = request_with_token(
        &pool,
        Method::PATCH,
        &format!("/api/organizations/{organization_id}/projects/{project_id}"),
        Some(json!({ "name": "Renamed", "location": "/srv/project" })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_project["name"], "Renamed");
    assert_eq!(updated_project["location"], "/srv/project");
    let (status, fetched_project) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/projects/{project_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched_project["name"], "Renamed");

    let (status, task) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/projects/{project_id}/tasks"),
        Some(json!({
            "title": "Ship release",
            "description": "Cut the release",
            "status": 0,
            "metadata": { "priority": "high" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let task_id = task["id"].as_str().unwrap();
    assert_eq!(task["organization_id"], organization_id);
    assert_eq!(task["project_id"], project_id);
    assert_eq!(task["created_by_actor_id"], session["user"]["actor_id"]);
    assert!(task["conversation_id"].is_string());
    assert_eq!(task["status"], 0);
    assert!(task["completed_at"].is_null());
    let (status, updated_task) = request_with_token(
        &pool,
        Method::PATCH,
        &format!("/api/projects/{project_id}/tasks/{task_id}"),
        Some(json!({
            "title": "Shipped release",
            "status": 3,
            "location": "/srv/project/release"
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_task["title"], "Shipped release");
    assert_eq!(updated_task["status"], 3);
    assert_eq!(updated_task["location"], "/srv/project/release");
    assert!(updated_task["completed_at"].is_string());
    let completed_at = updated_task["completed_at"].clone();
    let (status, cleared_task) = request_with_token(
        &pool,
        Method::PATCH,
        &format!("/api/projects/{project_id}/tasks/{task_id}"),
        Some(json!({
            "location": null,
            "assignee_agent_id": null,
            "parent_task_id": null
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(cleared_task["location"].is_null());
    assert!(cleared_task["assignee_agent_id"].is_null());
    assert_eq!(cleared_task["completed_at"], completed_at);
    let (status, project_tasks) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/projects/{project_id}/tasks"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(project_tasks.as_array().unwrap().len(), 1);
    let (status, _) = request_with_token(
        &pool,
        Method::DELETE,
        &format!("/api/projects/{project_id}/tasks/{task_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, archived_task) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/projects/{project_id}/tasks/{task_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(archived_task["is_archived"], true);
    let (status, _) = request_with_token(
        &pool,
        Method::DELETE,
        &format!("/api/organizations/{organization_id}/projects/{project_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, archived_project) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}/projects/{project_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(archived_project["is_archived"], true);
    let (status, _) = request_with_token(
        &pool,
        Method::DELETE,
        &format!("/api/organizations/{organization_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, archived_organization) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/organizations/{organization_id}"),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(archived_organization["is_archived"], true);
}

#[sqlx::test]
async fn agent_runtime_and_agent_crud_and_cross_organization_access(pool: PgPool) {
    let session = signup(&pool, "owner@example.com").await;
    let token = session["access_token"].as_str().unwrap();
    let organization = create_organization(&pool, token, "Acme").await;
    let organization_id = organization["id"].as_str().unwrap();
    let other_organization = create_organization(&pool, token, "Other").await;
    let other_id = other_organization["id"].as_str().unwrap();
    let runtimes_path = format!("/api/organizations/{organization_id}/agent-runtimes");
    let agents_path = format!("/api/organizations/{organization_id}/agents");
    let (status, runtime) = request_with_token(
        &pool,
        Method::POST,
        &runtimes_path,
        Some(json!({
            "organization_id": other_id,
            "name": "Team OpenCode",
            "kind": "opencode",
            "config": { "base_url": "http://127.0.0.1:4096" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(runtime["organization_id"], organization_id);
    let runtime_id = runtime["id"].as_str().unwrap();
    let runtime_path = format!("{runtimes_path}/{runtime_id}");
    let (status, updated_runtime) = request_with_token(
        &pool,
        Method::PATCH,
        &runtime_path,
        Some(json!({
            "name": "Updated OpenCode",
            "config": { "base_url": "http://127.0.0.1:4097" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_runtime["name"], "Updated OpenCode");
    assert_eq!(
        updated_runtime["config"]["base_url"],
        "http://127.0.0.1:4097"
    );
    let (status, agent) = request_with_token(
        &pool,
        Method::POST,
        &agents_path,
        Some(json!({
            "organization_id": other_id,
            "name": "coder",
            "agent_runtime_id": runtime_id,
            "config": { "agent": "build" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(agent["organization_id"], organization_id);
    let agent_id = agent["id"].as_str().unwrap();
    let agent_path = format!("{agents_path}/{agent_id}");
    for (resource, id) in [("agent-runtimes", runtime_id), ("agents", agent_id)] {
        let (status, items) = request_with_token(
            &pool,
            Method::GET,
            &format!("/api/organizations/{organization_id}/{resource}"),
            None,
            Some(token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(items.as_array().unwrap().len(), 1);
        assert_eq!(items[0]["id"], id);
        let other_path = format!("/api/organizations/{other_id}/{resource}");
        let (status, items) =
            request_with_token(&pool, Method::GET, &other_path, None, Some(token)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(items, json!([]));
        for (method, body) in [
            (Method::GET, None),
            (Method::PATCH, Some(json!({ "name": "Wrong organization" }))),
            (Method::DELETE, None),
        ] {
            let (status, _) = request_with_token(
                &pool,
                method,
                &format!("{other_path}/{id}"),
                body,
                Some(token),
            )
            .await;
            assert_eq!(status, StatusCode::NOT_FOUND);
        }
    }
    let (status, _) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{other_id}/agents"),
        Some(json!({ "name": "Wrong runtime", "agent_runtime_id": runtime_id })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let member = signup(&pool, "member@example.com").await;
    let member_token = member["access_token"].as_str().unwrap();
    organization_users::create(
        &pool,
        Uuid::parse_str(organization_id).unwrap(),
        Uuid::parse_str(member["user"]["id"].as_str().unwrap()).unwrap(),
        OrganizationRole::Member,
    )
    .await
    .unwrap();
    for (path, expected) in [
        (&agents_path, StatusCode::OK),
        (&runtimes_path, StatusCode::FORBIDDEN),
    ] {
        let (status, _) =
            request_with_token(&pool, Method::GET, path, None, Some(member_token)).await;
        assert_eq!(status, expected);
    }
    let (status, _) = request_with_token(
        &pool,
        Method::PATCH,
        &agent_path,
        Some(json!({ "name": "Member edit" })),
        Some(member_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, project) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/projects"),
        Some(json!({ "name": "Workspace", "location": "/workspace" })),
        Some(member_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let project_id = project["id"].as_str().unwrap();
    let (status, task) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/projects/{project_id}/tasks"),
        Some(json!({ "title": "Test invocation" })),
        Some(member_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let invocation = json!({ "task_id": task["id"], "prompt": "Test prompt" });
    let (status, _) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{other_id}/agents/{agent_id}/runs"),
        Some(invocation.clone()),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    apalis::initialize(&pool).await.unwrap();
    let (status, run) = request_with_token(
        &pool,
        Method::POST,
        &format!("{agent_path}/runs"),
        Some(invocation),
        Some(member_token),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(run["organization_id"], organization_id);
    assert_eq!(run["agent_id"], agent_id);
    let run_id = run["id"].as_str().unwrap();
    let (status, _) = request_with_token(
        &pool,
        Method::GET,
        &format!("/api/runs/{run_id}"),
        None,
        Some(member_token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, updated_agent) = request_with_token(
        &pool,
        Method::PATCH,
        &agent_path,
        Some(json!({
            "description": "Writes code",
            "config": { "agent": "plan" },
            "enabled": false
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_agent["description"], "Writes code");
    assert_eq!(updated_agent["config"]["agent"], "plan");
    assert_eq!(updated_agent["enabled"], false);
    let (status, error) =
        request_with_token(&pool, Method::DELETE, &runtime_path, None, Some(token)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error["errors"][0]["code"], "agent_runtime_in_use");
    let (status, _) =
        request_with_token(&pool, Method::DELETE, &agent_path, None, Some(token)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, archived_agent) =
        request_with_token(&pool, Method::GET, &agent_path, None, Some(token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(archived_agent["is_archived"], true);
    let (status, unused_runtime) = request_with_token(
        &pool,
        Method::POST,
        &runtimes_path,
        Some(json!({
            "name": "Unused",
            "kind": "opencode",
            "config": { "base_url": "http://127.0.0.1:4098" }
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = request_with_token(
        &pool,
        Method::DELETE,
        &format!("{runtimes_path}/{}", unused_runtime["id"].as_str().unwrap()),
        None,
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let outsider = signup(&pool, "outsider@example.com").await;
    let outsider_token = outsider["access_token"].as_str().unwrap();
    for uri in [&runtimes_path, &agents_path, &runtime_path, &agent_path] {
        let (status, _) =
            request_with_token(&pool, Method::GET, uri, None, Some(outsider_token)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    for uri in ["/api/agents", "/api/agent-runtimes"] {
        let (status, _) = request_with_token(&pool, Method::GET, uri, None, Some(token)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let (status, _) = request_with_token(
        &pool,
        Method::POST,
        &format!("/api/organizations/{organization_id}/projects"),
        Some(json!({
            "name": "Intrusion",
            "location": "/tmp"
        })),
        Some(outsider_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

async fn call_mcp(pool: &PgPool, token: Option<&str>, body: Value) -> (StatusCode, Value) {
    request_with_token(pool, Method::POST, "/mcp", Some(body), token).await
}

fn tool_json(response: &Value) -> Value {
    let text = response["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

#[sqlx::test]
async fn mcp_exposes_crud_tools_over_streamable_http(pool: PgPool) {
    let (status, _) = call_mcp(&pool, None, json!({})).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let session = signup(&pool, "mcp@example.com").await;
    let token = session["access_token"].as_str().unwrap();
    let (status, initialized) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(initialized["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(initialized["result"]["serverInfo"]["name"], "dawnplane");
    assert_eq!(
        initialized["result"]["capabilities"]["tools"]["listChanged"],
        false
    );
    let (status, _) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, tool_list) = call_mcp(
        &pool,
        Some(token),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tools = tool_list["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 30);
    for expected in [
        "list_organizations",
        "create_member",
        "create_project",
        "update_task",
        "update_agent_runtime",
        "delete_agent",
    ] {
        assert!(tools.iter().any(|tool| tool["name"] == expected));
    }
    let (_, org_response) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "create_organization", "arguments": { "name": "MCP Org" } }
        }),
    )
    .await;
    let organization = tool_json(&org_response);
    let organization_id = organization["id"].as_str().unwrap();
    let (_, runtime_response) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "create_agent_runtime",
                "arguments": {
                    "organization_id": organization_id,
                    "name": "MCP Runtime",
                    "kind": "opencode",
                    "config": { "base_url": "http://127.0.0.1:4096" }
                }
            }
        }),
    )
    .await;
    let runtime = tool_json(&runtime_response);
    assert_eq!(runtime["organization_id"], organization_id);
    let (_, agent_response) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "create_agent",
                "arguments": {
                    "organization_id": organization_id,
                    "name": "MCP Agent",
                    "agent_runtime_id": runtime["id"]
                }
            }
        }),
    )
    .await;
    let agent = tool_json(&agent_response);
    assert_eq!(agent["organization_id"], organization_id);
    assert_eq!(agent["agent_runtime_id"], runtime["id"]);
    let (_, project_response) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "create_project",
                "arguments": {
                    "organization_id": organization_id,
                    "name": "MCP Project",
                    "location": "/workspace/mcp"
                }
            }
        }),
    )
    .await;
    let project = tool_json(&project_response);
    let project_id = project["id"].as_str().unwrap();
    let (_, task_response) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "create_task",
                "arguments": { "project_id": project_id, "title": "MCP task" }
            }
        }),
    )
    .await;
    let task = tool_json(&task_response);
    let task_id = task["id"].as_str().unwrap();
    assert_eq!(task["status"], 0);
    let (_, updated_response) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "update_task",
                "arguments": {
                    "task_id": task_id,
                    "status": 3,
                    "location": "/workspace/mcp/task",
                    "assignee_agent_id": null
                }
            }
        }),
    )
    .await;
    let updated_task = tool_json(&updated_response);
    assert_eq!(updated_task["status"], 3);
    assert_eq!(updated_task["location"], "/workspace/mcp/task");
    assert!(updated_task["assignee_agent_id"].is_null());
    let (_, list_response) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "list_tasks",
                "arguments": { "project_id": project_id }
            }
        }),
    )
    .await;
    assert_eq!(tool_json(&list_response).as_array().unwrap().len(), 1);
    let (_, bad_args) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": { "name": "update_organization", "arguments": {} }
        }),
    )
    .await;
    assert_eq!(bad_args["result"]["isError"], true);
    let bad_args_error: Value =
        serde_json::from_str(bad_args["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(bad_args_error["code"], "field_invalid");
    assert_eq!(bad_args_error["data"]["field"], "arguments");
    let (_, unknown_tool) = call_mcp(
        &pool,
        Some(token),
        json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": { "name": "missing_tool", "arguments": {} }
        }),
    )
    .await;
    assert_eq!(unknown_tool["error"]["code"], -32602);
    let (status, ping) = request_with_token(
        &pool,
        Method::POST,
        "/mcp",
        Some(json!({ "jsonrpc": "2.0", "id": 10, "method": "ping" })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ping["result"], json!({}));
    let response = application(&pool)
        .oneshot(
            Request::get("/mcp")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let frame = response.into_body().frame().await.unwrap().unwrap();
    assert_eq!(
        frame.into_data().unwrap(),
        Bytes::from_static(b": connected\n\n")
    );
    let (_, unknown_method) = call_mcp(
        &pool,
        Some(token),
        json!({ "jsonrpc": "2.0", "id": 11, "method": "resources/list" }),
    )
    .await;
    assert_eq!(unknown_method["error"]["code"], -32601);
}
