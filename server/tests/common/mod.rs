use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use dawnplane::application::{Cache, CacheError};
use serde_json::Value;

#[allow(dead_code)]
pub fn decode_body(content_type: Option<&str>, bytes: &[u8]) -> Value {
    if bytes.is_empty() {
        return Value::Null;
    }
    if content_type.is_some_and(|value| value.starts_with("text/event-stream")) {
        let text = std::str::from_utf8(bytes).unwrap();
        let data = text
            .lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .collect::<Vec<_>>()
            .join("\n");
        return serde_json::from_str(&data).unwrap();
    }
    let body: Value = serde_json::from_slice(bytes).unwrap();
    match body["success"].as_bool() {
        Some(true) => {
            assert!(body.get("data").is_some());
            body["data"].clone()
        }
        Some(false) => {
            let errors = body["errors"].as_array().unwrap();
            assert!(!errors.is_empty());
            for error in errors {
                assert!(error["code"].is_string());
                assert!(error.get("data").is_some());
            }
            body
        }
        None => panic!("response is not an API envelope: {body}"),
    }
}

struct Entry {
    value: Vec<u8>,
    expires_at: Instant,
}

#[derive(Default)]
pub struct MemoryCache {
    entries: Mutex<HashMap<String, Entry>>,
}

impl MemoryCache {
    fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn remove_if_expired(entries: &mut HashMap<String, Entry>, key: &str, now: Instant) {
        if entries
            .get(key)
            .is_some_and(|entry| entry.expires_at <= now)
        {
            entries.remove(key);
        }
    }
}

#[async_trait]
impl Cache for MemoryCache {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError> {
        let mut entries = self.entries();
        Self::remove_if_expired(&mut entries, key, Instant::now());
        Ok(entries.get(key).map(|entry| entry.value.clone()))
    }

    async fn set(&self, key: &str, value: &[u8], ttl_seconds: u32) -> Result<(), CacheError> {
        self.entries().insert(
            key.to_owned(),
            Entry {
                value: value.to_vec(),
                expires_at: Instant::now() + Duration::from_secs(u64::from(ttl_seconds)),
            },
        );
        Ok(())
    }

    async fn add(&self, key: &str, value: &[u8], ttl_seconds: u32) -> Result<bool, CacheError> {
        let mut entries = self.entries();
        Self::remove_if_expired(&mut entries, key, Instant::now());
        if entries.contains_key(key) {
            return Ok(false);
        }
        entries.insert(
            key.to_owned(),
            Entry {
                value: value.to_vec(),
                expires_at: Instant::now() + Duration::from_secs(u64::from(ttl_seconds)),
            },
        );
        Ok(true)
    }

    async fn delete(&self, key: &str) -> Result<(), CacheError> {
        self.entries().remove(key);
        Ok(())
    }

    async fn increment(&self, key: &str, amount: u64) -> Result<Option<u64>, CacheError> {
        let mut entries = self.entries();
        Self::remove_if_expired(&mut entries, key, Instant::now());
        let Some(entry) = entries.get_mut(key) else {
            return Ok(None);
        };
        let current = std::str::from_utf8(&entry.value)
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| CacheError::new("counter is not a number"))?;
        let next = current.saturating_add(amount);
        entry.value = next.to_string().into_bytes();
        Ok(Some(next))
    }

    async fn ping(&self) -> Result<(), CacheError> {
        Ok(())
    }
}
