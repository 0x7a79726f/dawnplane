use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use super::error::AgentRuntimeError;
use super::opencode::OpenCodeAgentRuntime;
use super::runtime::AgentRuntimeAdapter;

pub struct AgentRuntimeRegistry {
    adapters: HashMap<&'static str, Arc<dyn AgentRuntimeAdapter>>,
}

impl AgentRuntimeRegistry {
    pub fn new() -> Self {
        let opencode: Arc<dyn AgentRuntimeAdapter> = Arc::new(OpenCodeAgentRuntime::new());
        let mut adapters = HashMap::new();
        adapters.insert(opencode.name(), opencode);
        Self { adapters }
    }

    pub fn get(&self, kind: &str) -> Result<Arc<dyn AgentRuntimeAdapter>, AgentRuntimeError> {
        self.adapters
            .get(kind)
            .cloned()
            .ok_or_else(|| AgentRuntimeError::Unsupported(kind.to_owned()))
    }

    pub fn validate_runtime_config(
        &self,
        kind: &str,
        config: &Value,
    ) -> Result<(), AgentRuntimeError> {
        self.get(kind)?.validate_runtime_config(config)
    }

    pub fn validate_agent_config(
        &self,
        kind: &str,
        config: &Value,
    ) -> Result<(), AgentRuntimeError> {
        self.get(kind)?.validate_agent_config(config)
    }
}

impl Default for AgentRuntimeRegistry {
    fn default() -> Self {
        Self::new()
    }
}
