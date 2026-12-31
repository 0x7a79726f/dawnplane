use std::fmt::{Debug, Display};
use std::str::FromStr;

use dawnplane::models::{
    ActorKind, OpenCodeConfiguration, RunStatus, SessionStatus, TaskStatus, ValidationError,
    validate_agent, validate_organization, validate_organization_role, validate_prompt,
    validate_task, validate_task_dependency, validate_user,
};
use uuid::Uuid;

fn assert_round_trip<T>(values: &[(T, &str)])
where
    T: Copy + Debug + PartialEq + Display + FromStr + serde::Serialize,
    T::Err: Debug,
{
    for &(value, expected) in values {
        assert_eq!(value.to_string(), expected);
        assert_eq!(T::from_str(expected).unwrap(), value);
        assert_eq!(
            serde_json::to_string(&value).unwrap(),
            format!("\"{expected}\"")
        );
    }
}

#[test]
fn session_status_values_round_trip() {
    let values = [
        (SessionStatus::Idle, "idle"),
        (SessionStatus::Running, "running"),
        (SessionStatus::Closed, "closed"),
        (SessionStatus::Failed, "failed"),
    ];
    assert_eq!(SessionStatus::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn actor_kind_values_round_trip() {
    let values = [
        (ActorKind::Human, "human"),
        (ActorKind::Agent, "agent"),
        (ActorKind::System, "system"),
    ];
    assert_eq!(ActorKind::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn task_status_values_round_trip() {
    let values = [
        (TaskStatus::Pending, "pending"),
        (TaskStatus::InProgress, "in_progress"),
        (TaskStatus::Blocked, "blocked"),
        (TaskStatus::Completed, "completed"),
        (TaskStatus::Failed, "failed"),
        (TaskStatus::Cancelled, "cancelled"),
    ];
    assert_eq!(TaskStatus::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn run_status_values_round_trip() {
    let values = [
        (RunStatus::Queued, "queued"),
        (RunStatus::Running, "running"),
        (RunStatus::Succeeded, "succeeded"),
        (RunStatus::Failed, "failed"),
        (RunStatus::Cancelled, "cancelled"),
        (RunStatus::ReconciliationPending, "reconciliation_pending"),
    ];
    assert_eq!(RunStatus::ALL.len(), values.len());
    assert_round_trip(&values);
}

#[test]
fn invalid_enum_value_is_rejected() {
    let err = SessionStatus::from_str("paused").unwrap_err();
    assert_eq!(err.enum_name, "SessionStatus");
    assert_eq!(err.value, "paused");
    assert_eq!(err.to_string(), "invalid SessionStatus value: \"paused\"");
}

#[test]
fn validation_rejects_blank_fields() {
    assert_eq!(
        validate_agent("  ", "test-runtime"),
        Err(ValidationError::Empty {
            field: "agent name"
        })
    );
    assert_eq!(
        validate_agent("planner", ""),
        Err(ValidationError::Empty {
            field: "agent runtime"
        })
    );
    assert_eq!(
        validate_organization(" "),
        Err(ValidationError::Empty {
            field: "organization name"
        })
    );
    assert_eq!(
        validate_organization_role(" "),
        Err(ValidationError::Empty {
            field: "organization role"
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
    assert!(validate_agent("planner", "test-runtime").is_ok());
    assert!(validate_organization("Acme").is_ok());
    assert!(validate_organization_role("member").is_ok());
    assert!(validate_user("Ada", "ada@example.com").is_ok());
    assert!(validate_task("Ship release").is_ok());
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
fn opencode_configuration_is_validated() {
    let valid = serde_json::json!({
        "base_url": "http://127.0.0.1:4096",
        "agent": "build"
    });
    let parsed = OpenCodeConfiguration::parse(&valid).unwrap();
    assert_eq!(parsed.base_url, "http://127.0.0.1:4096");
    assert_eq!(parsed.agent.as_deref(), Some("build"));
    assert!(OpenCodeConfiguration::parse(&serde_json::json!({})).is_err());
    assert!(OpenCodeConfiguration::parse(&serde_json::json!({ "base_url": "  " })).is_err());
    assert!(
        OpenCodeConfiguration::parse(&serde_json::json!({
            "base_url": "http://127.0.0.1:4096",
            "directory": "/workspace"
        }))
        .is_err()
    );
    assert!(
        OpenCodeConfiguration::parse(&serde_json::json!({
            "base_url": "ftp://example.com"
        }))
        .is_err()
    );
    assert!(
        OpenCodeConfiguration::parse(&serde_json::json!({
            "base_url": "http://127.0.0.1:4096",
            "unknown": true
        }))
        .is_err()
    );
}
