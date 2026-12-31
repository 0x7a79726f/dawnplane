use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("{field} must not be empty")]
    Empty { field: &'static str },
    #[error("invalid {field}: {reason}")]
    Invalid { field: &'static str, reason: String },
    #[error("task cannot depend on itself")]
    TaskSelfDependency,
}

pub(crate) fn require_non_empty(field: &'static str, value: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        return Err(ValidationError::Empty { field });
    }
    Ok(())
}

pub fn validate_prompt(prompt: &str) -> Result<(), ValidationError> {
    require_non_empty("prompt", prompt)
}

pub fn validate_agent(name: &str, runtime: &str) -> Result<(), ValidationError> {
    require_non_empty("agent name", name)?;
    require_non_empty("agent runtime", runtime)
}

pub fn validate_organization(name: &str) -> Result<(), ValidationError> {
    require_non_empty("organization name", name)
}

pub fn validate_organization_role(role: &str) -> Result<(), ValidationError> {
    require_non_empty("organization role", role)
}

pub fn validate_user(name: &str, email: &str) -> Result<(), ValidationError> {
    require_non_empty("user name", name)?;
    require_non_empty("user email", email)
}

pub fn validate_task(title: &str) -> Result<(), ValidationError> {
    require_non_empty("task title", title)
}

pub fn validate_task_dependency(
    task_id: Uuid,
    depends_on_task_id: Uuid,
) -> Result<(), ValidationError> {
    if task_id == depends_on_task_id {
        return Err(ValidationError::TaskSelfDependency);
    }
    Ok(())
}
