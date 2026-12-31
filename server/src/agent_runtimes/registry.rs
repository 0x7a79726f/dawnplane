use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use super::error::AgentRuntimeError;
use super::opencode::OpenCodeAgentRuntime;
use super::runtime::AgentRuntime;

pub struct AgentRuntimeRegistry {
    adapters: HashMap<&'static str, Arc<dyn AgentRuntime>>,
}

impl AgentRuntimeRegistry {
    pub fn new() -> Self {
        let opencode: Arc<dyn AgentRuntime> = Arc::new(OpenCodeAgentRuntime::new());
        let mut adapters = HashMap::new();
        adapters.insert(opencode.name(), opencode);
        Self { adapters }
    }

    pub fn get(&self, runtime: &str) -> Result<Arc<dyn AgentRuntime>, AgentRuntimeError> {
        self.adapters
            .get(runtime)
            .cloned()
            .ok_or_else(|| AgentRuntimeError::Unsupported(runtime.to_owned()))
    }

    pub fn validate_config(&self, runtime: &str, config: &Value) -> Result<(), AgentRuntimeError> {
        self.get(runtime)?.validate_config(config)
    }
}

impl Default for AgentRuntimeRegistry {
    fn default() -> Self {
        Self::new()
    }
}
