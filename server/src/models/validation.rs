use thiserror::Error;
use uuid::Uuid;

use crate::operations::ErrorCode;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("{field} must not be empty")]
    Empty { field: &'static str },
    #[error("invalid {field}: {reason}")]
    Invalid { field: &'static str, reason: String },
    #[error("task cannot depend on itself")]
    TaskSelfDependency,
}

impl ValidationError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Empty { .. } => ErrorCode::FieldRequired,
            Self::Invalid { .. } => ErrorCode::FieldInvalid,
            Self::TaskSelfDependency => ErrorCode::TaskSelfDependency,
        }
    }

    pub fn field(&self) -> Option<&'static str> {
        match self {
            Self::Empty { field } | Self::Invalid { field, .. } => Some(field),
            Self::TaskSelfDependency => None,
        }
    }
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

pub fn validate_agent(name: &str) -> Result<(), ValidationError> {
    require_non_empty("agent name", name)
}

pub fn validate_agent_runtime(name: &str) -> Result<(), ValidationError> {
    require_non_empty("agent runtime name", name)
}

pub fn validate_organization(name: &str) -> Result<(), ValidationError> {
    require_non_empty("organization name", name)
}

pub fn validate_user(name: &str, email: &str) -> Result<(), ValidationError> {
    require_non_empty("user name", name)?;
    require_non_empty("user email", email)
}

pub fn validate_email(email: &str) -> Result<(), ValidationError> {
    require_non_empty("user email", email)?;
    let mut parts = email.split('@');
    let valid = matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(local), Some(domain), None)
            if !local.is_empty() && !domain.is_empty() && !email.chars().any(char::is_whitespace)
    ) && email.len() <= 254;
    if !valid {
        return Err(ValidationError::Invalid {
            field: "user email",
            reason: "must be a valid email address".into(),
        });
    }
    Ok(())
}

pub fn validate_password(password: &str) -> Result<(), ValidationError> {
    require_non_empty("password", password)?;
    let length = password.chars().count();
    if !(8..=128).contains(&length) {
        return Err(ValidationError::Invalid {
            field: "password",
            reason: "must be between 8 and 128 characters".into(),
        });
    }
    Ok(())
}

pub fn validate_project(name: &str, location: &str) -> Result<(), ValidationError> {
    require_non_empty("project name", name)?;
    require_non_empty("project location", location)
}

pub fn validate_project_name(name: &str) -> Result<(), ValidationError> {
    require_non_empty("project name", name)
}

pub fn validate_project_location(location: &str) -> Result<(), ValidationError> {
    require_non_empty("project location", location)
}

pub fn validate_task(title: &str) -> Result<(), ValidationError> {
    require_non_empty("task title", title)
}

pub fn validate_task_location(location: &str) -> Result<(), ValidationError> {
    require_non_empty("task location", location)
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
