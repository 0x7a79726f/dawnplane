use async_trait::async_trait;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct CacheError(String);

impl CacheError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

#[async_trait]
pub trait Cache: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError>;
    async fn set(&self, key: &str, value: &[u8], ttl_seconds: u32) -> Result<(), CacheError>;
    async fn add(&self, key: &str, value: &[u8], ttl_seconds: u32) -> Result<bool, CacheError>;
    async fn delete(&self, key: &str) -> Result<(), CacheError>;
    async fn increment(&self, key: &str, amount: u64) -> Result<Option<u64>, CacheError>;
    async fn ping(&self) -> Result<(), CacheError>;
}
