use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use crate::models::Agent;

use super::error::AgentRuntimeError;

#[async_trait]
pub trait AgentRuntime: Send + Sync {
    fn name(&self) -> &'static str;
    fn validate_config(&self, config: &Value) -> Result<(), AgentRuntimeError>;
    async fn ensure_session(
        &self,
        agent: &Agent,
        session_id: Uuid,
        location: &str,
    ) -> Result<String, AgentRuntimeError>;
    async fn invoke(
        &self,
        agent: &Agent,
        runtime_session_id: &str,
        run_id: Uuid,
        prompt: &str,
    ) -> Result<Value, AgentRuntimeError>;
    async fn interrupt(
        &self,
        agent: &Agent,
        runtime_session_id: &str,
    ) -> Result<bool, AgentRuntimeError>;
}
