use std::convert::Infallible;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio_stream::StreamExt;
use uuid::Uuid;

use crate::application::ApplicationState;
use crate::models::{
    AgentCreatable, AgentRuntimeCreatable, AgentRuntimeUpdatable, AgentUpdatable, MemberCreatable,
    OrganizationCreatable, OrganizationUpdatable, Permission, ProjectCreatable, ProjectUpdatable,
    TaskCreatable, TaskUpdatable, User,
};
use crate::operations::{self, OperationError};

use super::authentication::AuthenticatedUser;
use super::error::{ApiError, operation_error_item};

const DEFAULT_PROTOCOL_VERSION: &str = "2025-06-18";
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] =
    &["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];

pub fn router() -> Router<ApplicationState> {
    Router::new().route("/mcp", get(handle_mcp_sse).post(handle_mcp))
}

async fn handle_mcp_sse(
    State(_state): State<ApplicationState>,
    AuthenticatedUser(_user): AuthenticatedUser,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let stream = tokio_stream::once(Ok(Event::default().comment("connected")))
        .chain(tokio_stream::pending::<Result<Event, Infallible>>());
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

async fn handle_mcp(
    State(state): State<ApplicationState>,
    AuthenticatedUser(user): AuthenticatedUser,
    body: Bytes,
) -> Result<Response, ApiError> {
    let value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => {
            return Ok(rpc_error(Value::Null, -32700, "parse error"));
        }
    };
    let Some(object) = value.as_object() else {
        return Ok(rpc_error(Value::Null, -32600, "invalid request"));
    };
    let id = object.get("id").cloned();
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Ok(rpc_error(
            id.unwrap_or(Value::Null),
            -32600,
            "invalid request",
        ));
    }
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        return Ok(rpc_error(
            id.unwrap_or(Value::Null),
            -32600,
            "invalid request",
        ));
    };
    let Some(id) = id else {
        return Ok(StatusCode::ACCEPTED.into_response());
    };
    let params = object.get("params").cloned().unwrap_or(Value::Null);
    match method {
        "initialize" => {
            let requested = params.get("protocolVersion").and_then(Value::as_str);
            let protocol_version = requested
                .filter(|version| SUPPORTED_PROTOCOL_VERSIONS.contains(version))
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            Ok(rpc_result(
                id,
                json!({
                    "protocolVersion": protocol_version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": {
                        "name": "dawnplane",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ))
        }
        "ping" => Ok(rpc_result(id, json!({}))),
        "tools/list" => Ok(rpc_result(id, json!({ "tools": tools() }))),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Ok(rpc_error(id, -32602, "tool name is required"));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));
            if !arguments.is_object() {
                return Ok(rpc_error(id, -32602, "tool arguments must be an object"));
            }
            match call_tool(&state, &user, name, arguments).await {
                Ok(result) => Ok(rpc_result(id, tool_result(result, false))),
                Err(ToolError::UnknownTool) => Ok(rpc_error(id, -32602, "unknown tool")),
                Err(ToolError::Operation(error)) => Ok(rpc_result(
                    id,
                    tool_result(json!(operation_error_item(error)), true),
                )),
            }
        }
        "notifications/initialized" | "notifications/cancelled" => {
            Ok(StatusCode::ACCEPTED.into_response())
        }
        _ => Ok(rpc_error(id, -32601, "method not found")),
    }
}

fn rpc_result(id: Value, result: Value) -> Response {
    rpc_response(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn rpc_error(id: Value, code: i32, message: &str) -> Response {
    rpc_response(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    }))
}

fn rpc_response(value: Value) -> Response {
    let event = Event::default().data(value.to_string());
    Sse::new(tokio_stream::once(Ok::<_, Infallible>(event))).into_response()
}

fn tool_result(value: Value, is_error: bool) -> Value {
    let text = match value {
        Value::String(text) => text,
        value => serde_json::to_string(&value).unwrap_or_else(|_| "null".into()),
    };
    let mut result = json!({ "content": [{ "type": "text", "text": text }] });
    if is_error {
        result["isError"] = json!(true);
    }
    result
}

enum ToolError {
    UnknownTool,
    Operation(OperationError),
}

impl From<OperationError> for ToolError {
    fn from(error: OperationError) -> Self {
        Self::Operation(error)
    }
}

impl From<crate::application::CacheError> for ToolError {
    fn from(error: crate::application::CacheError) -> Self {
        Self::Operation(error.into())
    }
}

fn args<T: serde::de::DeserializeOwned>(arguments: Value) -> Result<T, ToolError> {
    serde_json::from_value(arguments).map_err(|error| {
        ToolError::Operation(OperationError::Validation(
            crate::models::ValidationError::Invalid {
                field: "arguments",
                reason: error.to_string(),
            },
        ))
    })
}

fn invalid(field: &'static str, reason: &str) -> ToolError {
    ToolError::Operation(OperationError::Validation(
        crate::models::ValidationError::Invalid {
            field,
            reason: reason.into(),
        },
    ))
}

async fn call_tool(
    state: &ApplicationState,
    user: &User,
    name: &str,
    arguments: Value,
) -> Result<Value, ToolError> {
    let value = match name {
        "list_organizations" => {
            json!(operations::list_organizations(&state.pool, user.id).await?)
        }
        "get_organization" => {
            let request: OrganizationIdArgs = args(arguments)?;
            state
                .authorization
                .require(
                    user.id,
                    request.organization_id,
                    Permission::OrganizationRead,
                )
                .await?;
            json!(operations::get_organization(&state.pool, request.organization_id).await?)
        }
        "create_organization" => {
            let request: OrganizationCreatable = args(arguments)?;
            let organization =
                operations::create_organization(&state.pool, user.id, request).await?;
            state
                .authorization
                .invalidate_role(organization.id, user.id)
                .await?;
            json!(organization)
        }
        "update_organization" => {
            let request: UpdateOrganizationArgs = args(arguments)?;
            state
                .authorization
                .require(
                    user.id,
                    request.organization_id,
                    Permission::OrganizationManage,
                )
                .await?;
            json!(
                operations::update_organization(
                    &state.pool,
                    request.organization_id,
                    OrganizationUpdatable { name: request.name },
                )
                .await?
            )
        }
        "delete_organization" => {
            let request: OrganizationIdArgs = args(arguments)?;
            state
                .authorization
                .require(
                    user.id,
                    request.organization_id,
                    Permission::OrganizationManage,
                )
                .await?;
            json!(operations::archive_organization(&state.pool, request.organization_id).await?)
        }
        "list_members" => {
            let request: OrganizationIdArgs = args(arguments)?;
            state
                .authorization
                .require(
                    user.id,
                    request.organization_id,
                    Permission::OrganizationRead,
                )
                .await?;
            json!(operations::list_members(&state.pool, request.organization_id).await?)
        }
        "get_member" => {
            let request: MemberIdArgs = args(arguments)?;
            state
                .authorization
                .require(
                    user.id,
                    request.organization_id,
                    Permission::OrganizationRead,
                )
                .await?;
            json!(
                operations::get_member(&state.pool, request.organization_id, request.user_id)
                    .await?
            )
        }
        "create_member" => {
            let request: CreateMemberArgs = args(arguments)?;
            let actor_role = state
                .authorization
                .require(user.id, request.organization_id, Permission::MemberManage)
                .await?;
            let member = operations::create_member(
                &state.pool,
                actor_role,
                request.organization_id,
                MemberCreatable {
                    role: request.role,
                    email: request.email,
                    name: request.name,
                },
            )
            .await?;
            state
                .authorization
                .invalidate_role(request.organization_id, member.user.id)
                .await?;
            json!(member)
        }
        "update_member" => {
            let request: UpdateMemberArgs = args(arguments)?;
            let actor_role = state
                .authorization
                .require(user.id, request.organization_id, Permission::MemberManage)
                .await?;
            let member = operations::update_member(
                &state.pool,
                actor_role,
                request.organization_id,
                request.user_id,
                request.role,
            )
            .await?;
            state
                .authorization
                .invalidate_role(request.organization_id, request.user_id)
                .await?;
            json!(member)
        }
        "delete_member" => {
            let request: MemberIdArgs = args(arguments)?;
            let actor_role = state
                .authorization
                .require(user.id, request.organization_id, Permission::MemberManage)
                .await?;
            operations::delete_member(
                &state.pool,
                actor_role,
                request.organization_id,
                request.user_id,
            )
            .await?;
            state
                .authorization
                .invalidate_role(request.organization_id, request.user_id)
                .await?;
            json!({ "deleted": true })
        }
        "list_projects" => {
            let request: ListProjectsArgs = args(arguments)?;
            if let Some(organization_id) = request.organization_id {
                state
                    .authorization
                    .require(user.id, organization_id, Permission::ProjectRead)
                    .await?;
                json!(
                    operations::list_projects_for_organization(&state.pool, organization_id)
                        .await?
                )
            } else {
                json!(operations::list_projects_for_user(&state.pool, user.id).await?)
            }
        }
        "get_project" => {
            let request: ProjectIdArgs = args(arguments)?;
            let project = operations::get_project(&state.pool, request.project_id).await?;
            state
                .authorization
                .require(user.id, project.organization_id, Permission::ProjectRead)
                .await?;
            json!(project)
        }
        "create_project" => {
            let request: ProjectCreatable = args(arguments)?;
            let organization_id = request
                .organization_id
                .ok_or_else(|| invalid("organization_id", "is required"))?;
            state
                .authorization
                .require(user.id, organization_id, Permission::ProjectManage)
                .await?;
            json!(operations::create_project(&state.pool, Some(organization_id), request).await?)
        }
        "update_project" => {
            let request: UpdateProjectArgs = args(arguments)?;
            let project = operations::get_project(&state.pool, request.project_id).await?;
            state
                .authorization
                .require(user.id, project.organization_id, Permission::ProjectManage)
                .await?;
            json!(
                operations::update_project(
                    &state.pool,
                    request.project_id,
                    ProjectUpdatable {
                        name: request.name,
                        location: request.location,
                    },
                )
                .await?
            )
        }
        "delete_project" => {
            let request: ProjectIdArgs = args(arguments)?;
            let project = operations::get_project(&state.pool, request.project_id).await?;
            state
                .authorization
                .require(user.id, project.organization_id, Permission::ProjectManage)
                .await?;
            json!(operations::delete_project(&state.pool, request.project_id).await?)
        }
        "list_tasks" => {
            let request: ListTasksArgs = args(arguments)?;
            if let Some(project_id) = request.project_id {
                let project = operations::get_project(&state.pool, project_id).await?;
                state
                    .authorization
                    .require(user.id, project.organization_id, Permission::TaskRead)
                    .await?;
                json!(operations::list_tasks_for_project(&state.pool, project_id).await?)
            } else {
                let mut tasks = operations::list_tasks_for_user(&state.pool, user.id).await?;
                if let Some(organization_id) = request.organization_id {
                    state
                        .authorization
                        .require(user.id, organization_id, Permission::TaskRead)
                        .await?;
                    tasks.retain(|task| task.organization_id == organization_id);
                }
                json!(tasks)
            }
        }
        "get_task" => {
            let request: TaskIdArgs = args(arguments)?;
            let task = operations::get_task(&state.pool, request.task_id).await?;
            state
                .authorization
                .require(user.id, task.organization_id, Permission::TaskRead)
                .await?;
            json!(task)
        }
        "create_task" => {
            let request: TaskCreatable = args(arguments)?;
            let project_id = request
                .project_id
                .ok_or_else(|| invalid("project_id", "is required"))?;
            let project = operations::get_project(&state.pool, project_id).await?;
            state
                .authorization
                .require(user.id, project.organization_id, Permission::TaskManage)
                .await?;
            json!(operations::create_task(&state.pool, user.actor_id, request).await?)
        }
        "update_task" => {
            let request: UpdateTaskArgs = args(arguments)?;
            let task = operations::get_task(&state.pool, request.task_id).await?;
            state
                .authorization
                .require(user.id, task.organization_id, Permission::TaskManage)
                .await?;
            json!(operations::update_task(&state.pool, request.task_id, request.task).await?)
        }
        "delete_task" => {
            let request: TaskIdArgs = args(arguments)?;
            let task = operations::get_task(&state.pool, request.task_id).await?;
            state
                .authorization
                .require(user.id, task.organization_id, Permission::TaskManage)
                .await?;
            json!(operations::delete_task(&state.pool, request.task_id).await?)
        }
        "list_agent_runtimes" => {
            json!(operations::list_agent_runtimes(&state.pool, user.id).await?)
        }
        "get_agent_runtime" => {
            let request: AgentRuntimeIdArgs = args(arguments)?;
            let runtime =
                operations::get_agent_runtime(&state.pool, request.agent_runtime_id).await?;
            state
                .authorization
                .require(
                    user.id,
                    runtime.organization_id,
                    Permission::AgentRuntimeManage,
                )
                .await?;
            json!(runtime)
        }
        "create_agent_runtime" => {
            let request: OrganizationCreateArgs<AgentRuntimeCreatable> = args(arguments)?;
            state
                .authorization
                .require(
                    user.id,
                    request.organization_id,
                    Permission::AgentRuntimeManage,
                )
                .await?;
            json!(
                operations::create_agent_runtime(
                    &state.pool,
                    &state.agent_runtimes,
                    request.organization_id,
                    request.resource,
                )
                .await?
            )
        }
        "update_agent_runtime" => {
            let request: UpdateAgentRuntimeArgs = args(arguments)?;
            let runtime =
                operations::get_agent_runtime(&state.pool, request.agent_runtime_id).await?;
            state
                .authorization
                .require(
                    user.id,
                    runtime.organization_id,
                    Permission::AgentRuntimeManage,
                )
                .await?;
            json!(
                operations::update_agent_runtime(
                    &state.pool,
                    &state.agent_runtimes,
                    request.agent_runtime_id,
                    AgentRuntimeUpdatable {
                        name: request.name,
                        kind: request.kind,
                        config: request.config,
                    },
                )
                .await?
            )
        }
        "delete_agent_runtime" => {
            let request: AgentRuntimeIdArgs = args(arguments)?;
            let runtime =
                operations::get_agent_runtime(&state.pool, request.agent_runtime_id).await?;
            state
                .authorization
                .require(
                    user.id,
                    runtime.organization_id,
                    Permission::AgentRuntimeManage,
                )
                .await?;
            operations::delete_agent_runtime(&state.pool, request.agent_runtime_id).await?;
            json!({ "deleted": true })
        }
        "list_agents" => json!(operations::list_agents(&state.pool, user.id).await?),
        "get_agent" => {
            let request: AgentIdArgs = args(arguments)?;
            let agent = operations::get_agent(&state.pool, request.agent_id).await?;
            state
                .authorization
                .require(user.id, agent.organization_id, Permission::AgentRead)
                .await?;
            json!(agent)
        }
        "create_agent" => {
            let request: OrganizationCreateArgs<AgentCreatable> = args(arguments)?;
            state
                .authorization
                .require(user.id, request.organization_id, Permission::AgentManage)
                .await?;
            json!(
                operations::create_agent(
                    &state.pool,
                    &state.agent_runtimes,
                    request.organization_id,
                    request.resource,
                )
                .await?
            )
        }
        "update_agent" => {
            let request: UpdateAgentArgs = args(arguments)?;
            let agent = operations::get_agent(&state.pool, request.agent_id).await?;
            state
                .authorization
                .require(user.id, agent.organization_id, Permission::AgentManage)
                .await?;
            json!(
                operations::update_agent(
                    &state.pool,
                    &state.agent_runtimes,
                    request.agent_id,
                    AgentUpdatable {
                        name: request.name,
                        description: request.description,
                        agent_runtime_id: request.agent_runtime_id,
                        config: request.config,
                        enabled: request.enabled,
                    },
                )
                .await?
            )
        }
        "delete_agent" => {
            let request: AgentIdArgs = args(arguments)?;
            let agent = operations::get_agent(&state.pool, request.agent_id).await?;
            state
                .authorization
                .require(user.id, agent.organization_id, Permission::AgentManage)
                .await?;
            json!(operations::delete_agent(&state.pool, request.agent_id).await?)
        }
        _ => return Err(ToolError::UnknownTool),
    };
    Ok(value)
}

#[derive(Deserialize)]
struct OrganizationIdArgs {
    organization_id: Uuid,
}
#[derive(Deserialize)]
struct OrganizationCreateArgs<T> {
    organization_id: Uuid,
    #[serde(flatten)]
    resource: T,
}
#[derive(Deserialize)]
struct MemberIdArgs {
    organization_id: Uuid,
    user_id: Uuid,
}
#[derive(Deserialize)]
struct UpdateOrganizationArgs {
    organization_id: Uuid,
    #[serde(default)]
    name: Option<String>,
}
#[derive(Deserialize)]
struct CreateMemberArgs {
    organization_id: Uuid,
    role: crate::models::OrganizationRole,
    email: String,
    name: String,
}
#[derive(Deserialize)]
struct UpdateMemberArgs {
    organization_id: Uuid,
    user_id: Uuid,
    role: crate::models::OrganizationRole,
}
#[derive(Deserialize)]
struct ListProjectsArgs {
    #[serde(default)]
    organization_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct ProjectIdArgs {
    project_id: Uuid,
}
#[derive(Deserialize)]
struct UpdateProjectArgs {
    project_id: Uuid,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    location: Option<String>,
}
#[derive(Deserialize)]
struct ListTasksArgs {
    #[serde(default)]
    project_id: Option<Uuid>,
    #[serde(default)]
    organization_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct TaskIdArgs {
    task_id: Uuid,
}
#[derive(Deserialize)]
struct UpdateTaskArgs {
    task_id: Uuid,
    #[serde(flatten)]
    task: TaskUpdatable,
}
#[derive(Deserialize)]
struct AgentRuntimeIdArgs {
    agent_runtime_id: Uuid,
}
#[derive(Deserialize)]
struct UpdateAgentRuntimeArgs {
    agent_runtime_id: Uuid,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    config: Option<Value>,
}
#[derive(Deserialize)]
struct AgentIdArgs {
    agent_id: Uuid,
}
#[derive(Deserialize)]
struct UpdateAgentArgs {
    agent_id: Uuid,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    agent_runtime_id: Option<Uuid>,
    #[serde(default)]
    config: Option<Value>,
    #[serde(default)]
    enabled: Option<bool>,
}

fn tools() -> Vec<Value> {
    let string = json!({ "type": "string" });
    let uuid = json!({ "type": "string", "format": "uuid" });
    let optional_string = json!({ "type": ["string", "null"] });
    let role = json!({ "type": "integer", "enum": [0, 1, 2] });
    let status = json!({ "type": "integer", "enum": [0, 1, 2, 3, 4, 5] });
    let object = json!({ "type": "object" });
    vec![
        tool(
            "list_organizations",
            "List organizations the caller belongs to.",
            json!({}),
            &[],
        ),
        tool(
            "get_organization",
            "Fetch an organization.",
            json!({ "organization_id": uuid }),
            &["organization_id"],
        ),
        tool(
            "create_organization",
            "Create an organization.",
            json!({ "name": string }),
            &["name"],
        ),
        tool(
            "update_organization",
            "Rename an organization.",
            json!({ "organization_id": uuid, "name": string }),
            &["organization_id", "name"],
        ),
        tool(
            "delete_organization",
            "Archive an organization.",
            json!({ "organization_id": uuid }),
            &["organization_id"],
        ),
        tool(
            "list_members",
            "List organization members and roles.",
            json!({ "organization_id": uuid }),
            &["organization_id"],
        ),
        tool(
            "get_member",
            "Fetch one organization member.",
            json!({ "organization_id": uuid, "user_id": uuid }),
            &["organization_id", "user_id"],
        ),
        tool(
            "create_member",
            "Create an organization member.",
            json!({ "organization_id": uuid, "role": role, "email": string, "name": string }),
            &["organization_id", "role", "email", "name"],
        ),
        tool(
            "update_member",
            "Change an organization member role.",
            json!({ "organization_id": uuid, "user_id": uuid, "role": role }),
            &["organization_id", "user_id", "role"],
        ),
        tool(
            "delete_member",
            "Remove an organization member.",
            json!({ "organization_id": uuid, "user_id": uuid }),
            &["organization_id", "user_id"],
        ),
        tool(
            "list_projects",
            "List projects, optionally for one organization.",
            json!({ "organization_id": uuid }),
            &[],
        ),
        tool(
            "get_project",
            "Fetch a project.",
            json!({ "project_id": uuid }),
            &["project_id"],
        ),
        tool(
            "create_project",
            "Create a project in an organization.",
            json!({ "organization_id": uuid, "name": string, "location": string }),
            &["organization_id", "name", "location"],
        ),
        tool(
            "update_project",
            "Update a project name or workspace location.",
            json!({ "project_id": uuid, "name": string, "location": string }),
            &["project_id"],
        ),
        tool(
            "delete_project",
            "Archive a project.",
            json!({ "project_id": uuid }),
            &["project_id"],
        ),
        tool(
            "list_tasks",
            "List tasks, optionally filtered by project or organization.",
            json!({ "project_id": uuid, "organization_id": uuid }),
            &[],
        ),
        tool(
            "get_task",
            "Fetch a task.",
            json!({ "task_id": uuid }),
            &["task_id"],
        ),
        tool(
            "create_task",
            "Create a task in a project. A conversation is created when omitted.",
            json!({
                "organization_id": uuid,
                "project_id": uuid,
                "conversation_id": uuid,
                "parent_task_id": uuid,
                "title": string,
                "description": string,
                "status": status,
                "assignee_agent_id": uuid,
                "location": string,
                "metadata": object
            }),
            &["project_id", "title"],
        ),
        tool(
            "update_task",
            "Update a task. Null clears assignee_agent_id, parent_task_id, or location.",
            json!({
                "task_id": uuid,
                "title": string,
                "description": string,
                "status": status,
                "assignee_agent_id": optional_string,
                "parent_task_id": optional_string,
                "location": optional_string,
                "metadata": object
            }),
            &["task_id"],
        ),
        tool(
            "delete_task",
            "Archive a task.",
            json!({ "task_id": uuid }),
            &["task_id"],
        ),
        tool(
            "list_agent_runtimes",
            "List agent runtimes visible to the caller.",
            json!({}),
            &[],
        ),
        tool(
            "get_agent_runtime",
            "Fetch an agent runtime.",
            json!({ "agent_runtime_id": uuid }),
            &["agent_runtime_id"],
        ),
        tool(
            "create_agent_runtime",
            "Create an agent runtime.",
            json!({ "organization_id": uuid, "name": string, "kind": string, "config": object }),
            &["organization_id", "name", "kind"],
        ),
        tool(
            "update_agent_runtime",
            "Update an agent runtime. Subsequent runs use the new configuration.",
            json!({ "agent_runtime_id": uuid, "name": string, "kind": string, "config": object }),
            &["agent_runtime_id"],
        ),
        tool(
            "delete_agent_runtime",
            "Delete an unused agent runtime.",
            json!({ "agent_runtime_id": uuid }),
            &["agent_runtime_id"],
        ),
        tool(
            "list_agents",
            "List agents visible to the caller.",
            json!({}),
            &[],
        ),
        tool(
            "get_agent",
            "Fetch an agent.",
            json!({ "agent_id": uuid }),
            &["agent_id"],
        ),
        tool(
            "create_agent",
            "Create an agent.",
            json!({
                "organization_id": uuid,
                "name": string,
                "description": string,
                "agent_runtime_id": uuid,
                "config": object,
                "enabled": { "type": "boolean" }
            }),
            &["organization_id", "name", "agent_runtime_id"],
        ),
        tool(
            "update_agent",
            "Update an agent. Subsequent runs use the new configuration.",
            json!({
                "agent_id": uuid,
                "name": string,
                "description": string,
                "agent_runtime_id": uuid,
                "config": object,
                "enabled": { "type": "boolean" }
            }),
            &["agent_id"],
        ),
        tool(
            "delete_agent",
            "Archive an agent.",
            json!({ "agent_id": uuid }),
            &["agent_id"],
        ),
    ]
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        }
    })
}
