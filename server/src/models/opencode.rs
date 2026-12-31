use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::models::validation::{ValidationError, require_non_empty};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenCodeConfiguration {
    pub base_url: String,
    #[serde(default)]
    pub agent: Option<String>,
}

impl OpenCodeConfiguration {
    pub fn parse(value: &Value) -> Result<Self, ValidationError> {
        let config: Self =
            serde_json::from_value(value.clone()).map_err(|err| ValidationError::Invalid {
                field: "opencode config",
                reason: err.to_string(),
            })?;
        require_non_empty("opencode base_url", &config.base_url)?;
        let url = Url::parse(&config.base_url).map_err(|err| ValidationError::Invalid {
            field: "opencode base_url",
            reason: err.to_string(),
        })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(ValidationError::Invalid {
                field: "opencode base_url",
                reason: "must use http or https".into(),
            });
        }
        if let Some(agent) = &config.agent {
            require_non_empty("opencode agent", agent)?;
        }
        Ok(config)
    }
}
