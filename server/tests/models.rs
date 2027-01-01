use std::fmt::{Debug, Display};

use dawnplane::models::{
    ActorKind, OpenCodeAgentConfiguration, OpenCodeRuntimeConfiguration, OrganizationRole,
    Permission, RunStatus, SessionStatus, TaskStatus, ValidationError, validate_agent,
    validate_agent_runtime, validate_email, validate_organization, validate_password,
    validate_prompt, validate_task, validate_task_dependency, validate_user,
};
use uuid::Uuid;

fn assert_round_trip<T>(values: &[(T, i32)])
where
    T: Copy
        + Debug
        + Display
        + PartialEq
        + TryFrom<i32>
        + serde::Serialize
        + serde::de::DeserializeOwned
        + Into<i32>,
    T::Error: Debug,
{
    for &(value, expected) in values {
        assert_eq!(Into::<i32>::into(value), expected);
        assert_eq!(value.to_string(), expected.to_string());
        assert_eq!(T::try_from(expected).unwrap(), value);
        assert_eq!(serde_json::to_string(&value).unwrap(), expected.to_string());
        assert_eq!(
            serde_json::from_str::<T>(&expected.to_string()).unwrap(),
            value
        );
    }
}

#[test]
fn session_status_values_round_trip() {
    let values = [
        (SessionStatus::Idle, 0),
        (SessionStatus::Running, 1),
        (SessionStatus::Closed, 2),
        (SessionStatus::Failed, 3),
    ];
    assert_eq!(SessionStatus::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn actor_kind_values_round_trip() {
    let values = [
        (ActorKind::Human, 0),
        (ActorKind::Agent, 1),
        (ActorKind::System, 2),
    ];
    assert_eq!(ActorKind::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn task_status_values_round_trip() {
    let values = [
        (TaskStatus::Pending, 0),
        (TaskStatus::InProgress, 1),
        (TaskStatus::Blocked, 2),
        (TaskStatus::Completed, 3),
        (TaskStatus::Failed, 4),
        (TaskStatus::Cancelled, 5),
    ];
    assert_eq!(TaskStatus::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn run_status_values_round_trip() {
    let values = [
        (RunStatus::Queued, 0),
        (RunStatus::Running, 1),
        (RunStatus::Succeeded, 2),
        (RunStatus::Failed, 3),
        (RunStatus::Cancelled, 4),
        (RunStatus::ReconciliationPending, 5),
    ];
    assert_eq!(RunStatus::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn organization_role_values_round_trip() {
    let values = [
        (OrganizationRole::Member, 0),
        (OrganizationRole::Admin, 1),
        (OrganizationRole::Owner, 2),
    ];
    assert_eq!(OrganizationRole::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn roles_map_to_permissions() {
    let member_allowed = [
        Permission::OrganizationRead,
        Permission::AgentRead,
        Permission::RunRead,
        Permission::AgentInvoke,
    ];
    let admin_only = [
        Permission::OrganizationManage,
        Permission::MemberManage,
        Permission::AgentManage,
        Permission::AgentRuntimeManage,
        Permission::RunManage,
    ];
    for permission in member_allowed {
        assert!(OrganizationRole::Member.allows(permission));
        assert!(OrganizationRole::Admin.allows(permission));
        assert!(OrganizationRole::Owner.allows(permission));
    }
    for permission in admin_only {
        assert!(!OrganizationRole::Member.allows(permission));
        assert!(OrganizationRole::Admin.allows(permission));
        assert!(OrganizationRole::Owner.allows(permission));
    }
    assert!(OrganizationRole::Admin.can_assign(OrganizationRole::Member));
    assert!(OrganizationRole::Admin.can_assign(OrganizationRole::Admin));
    assert!(!OrganizationRole::Admin.can_assign(OrganizationRole::Owner));
    assert!(!OrganizationRole::Member.can_assign(OrganizationRole::Member));
    assert!(OrganizationRole::Owner.can_assign(OrganizationRole::Owner));
}

#[test]
fn invalid_enum_value_is_rejected() {
    let err = SessionStatus::try_from(99).unwrap_err();
    assert_eq!(err.enum_name, "SessionStatus");
    assert_eq!(err.value, 99);
    assert_eq!(err.to_string(), "invalid SessionStatus value: 99");
    assert!(serde_json::from_str::<SessionStatus>("99").is_err());
    assert!(serde_json::from_str::<SessionStatus>("\"idle\"").is_err());
}

#[test]
fn validation_rejects_blank_fields() {
    assert_eq!(
        validate_agent("  "),
        Err(ValidationError::Empty {
            field: "agent name"
        })
    );
    assert_eq!(
        validate_agent_runtime(""),
        Err(ValidationError::Empty {
            field: "agent runtime name"
        })
    );
    assert_eq!(
        validate_organization(" "),
        Err(ValidationError::Empty {
            field: "organization name"
        })
    );
    assert_eq!(
        validate_user(" ", "ada@example.com"),
        Err(ValidationError::Empty { field: "user name" })
    );
    assert_eq!(
        validate_user("Ada", " "),
        Err(ValidationError::Empty {
            field: "user email"
        })
    );
    assert_eq!(
        validate_task("  "),
        Err(ValidationError::Empty {
            field: "task title"
        })
    );
}

#[test]
fn validation_accepts_valid_values() {
    assert!(validate_agent("planner").is_ok());
    assert!(validate_agent_runtime("Team OpenCode").is_ok());
    assert!(validate_organization("Acme").is_ok());
    assert!(validate_user("Ada", "ada@example.com").is_ok());
    assert!(validate_task("Ship release").is_ok());
}

#[test]
fn signup_credentials_are_validated() {
    assert!(validate_email("ada@example.com").is_ok());
    assert!(validate_password("correct horse battery staple").is_ok());
    assert!(validate_email("ada").is_err());
    assert!(validate_email("ada @example.com").is_err());
    assert!(validate_email("ada@@example.com").is_err());
    assert!(validate_password("short").is_err());
}

#[test]
fn task_dependency_rejects_self_dependency() {
    let task_id = Uuid::new_v4();
    assert_eq!(
        validate_task_dependency(task_id, task_id),
        Err(ValidationError::TaskSelfDependency)
    );
    assert!(validate_task_dependency(task_id, Uuid::new_v4()).is_ok());
}

#[test]
fn prompt_must_not_be_empty() {
    assert_eq!(
        validate_prompt(" "),
        Err(ValidationError::Empty { field: "prompt" })
    );
    assert!(validate_prompt("Do the thing").is_ok());
}

#[test]
fn opencode_runtime_configuration_is_validated() {
    let parsed = OpenCodeRuntimeConfiguration::parse(
        &serde_json::json!({ "base_url": "http://127.0.0.1:4096" }),
    )
    .unwrap();
    assert_eq!(parsed.base_url, "http://127.0.0.1:4096");
    assert!(OpenCodeRuntimeConfiguration::parse(&serde_json::json!({})).is_err());
    assert!(OpenCodeRuntimeConfiguration::parse(&serde_json::json!({ "base_url": "  " })).is_err());
    assert!(
        OpenCodeRuntimeConfiguration::parse(&serde_json::json!({
            "base_url": "ftp://example.com"
        }))
        .is_err()
    );
    assert!(
        OpenCodeRuntimeConfiguration::parse(&serde_json::json!({
            "base_url": "http://127.0.0.1:4096",
            "agent": "build"
        }))
        .is_err()
    );
}

#[test]
fn opencode_agent_configuration_is_validated() {
    let parsed =
        OpenCodeAgentConfiguration::parse(&serde_json::json!({ "agent": "build" })).unwrap();
    assert_eq!(parsed.agent.as_deref(), Some("build"));
    assert!(OpenCodeAgentConfiguration::parse(&serde_json::json!({})).is_ok());
    assert!(OpenCodeAgentConfiguration::parse(&serde_json::json!({ "agent": " " })).is_err());
    assert!(
        OpenCodeAgentConfiguration::parse(&serde_json::json!({
            "base_url": "http://127.0.0.1:4096"
        }))
        .is_err()
    );
}
