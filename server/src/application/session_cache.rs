use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::infrastructure::postgres::refresh_tokens;
use crate::models::User;
use crate::operations::OperationError;

use super::{ACCESS_TOKEN_TTL_SECONDS, Cache, CacheError, REFRESH_TOKEN_TTL_DAYS};

const SESSION_CACHE_TTL_SECONDS: u32 = ACCESS_TOKEN_TTL_SECONDS as u32;
const GENERATION_CACHE_TTL_SECONDS: u32 = REFRESH_TOKEN_TTL_DAYS as u32 * 24 * 60 * 60;

#[derive(Serialize, Deserialize)]
struct CachedSession {
    generation: String,
    user: User,
}

fn session_cache_key(session_id: Uuid) -> String {
    format!("dawnplane:session:{session_id}")
}

fn generation_cache_key(user_id: Uuid) -> String {
    format!("dawnplane:user_generation:{user_id}")
}

pub async fn get_authenticated_user(
    pool: &PgPool,
    cache: &dyn Cache,
    session_id: Uuid,
    user_id: Uuid,
) -> Result<Option<User>, OperationError> {
    if let Some(user) = read_cached_session(cache, session_id, user_id).await? {
        return Ok(Some(user));
    }
    let user = refresh_tokens::get_active_user(pool, session_id, user_id).await?;
    match &user {
        Some(user) => cache_session(cache, session_id, user).await?,
        None => delete_key(cache, &session_cache_key(session_id)).await?,
    }
    Ok(user)
}

async fn read_cached_session(
    cache: &dyn Cache,
    session_id: Uuid,
    user_id: Uuid,
) -> Result<Option<User>, CacheError> {
    let Some(bytes) = cache.get(&session_cache_key(session_id)).await? else {
        return Ok(None);
    };
    let Ok(session) = serde_json::from_slice::<CachedSession>(&bytes) else {
        return Ok(None);
    };
    if session.user.id != user_id {
        return Ok(None);
    }
    let Some(generation) = cache.get(&generation_cache_key(user_id)).await? else {
        return Ok(None);
    };
    if generation != session.generation.as_bytes() {
        return Ok(None);
    }
    Ok(Some(session.user))
}

async fn cache_session(cache: &dyn Cache, session_id: Uuid, user: &User) -> Result<(), CacheError> {
    let generation_key = generation_cache_key(user.id);
    let generation = if cache
        .add(&generation_key, b"0", GENERATION_CACHE_TTL_SECONDS)
        .await?
    {
        "0".to_owned()
    } else {
        let Some(bytes) = cache.get(&generation_key).await? else {
            return Ok(());
        };
        let Ok(generation) = String::from_utf8(bytes) else {
            return Ok(());
        };
        generation
    };
    let value = serde_json::to_vec(&CachedSession {
        generation,
        user: user.clone(),
    })
    .map_err(|error| CacheError::new(error.to_string()))?;
    cache
        .set(
            &session_cache_key(session_id),
            &value,
            SESSION_CACHE_TTL_SECONDS,
        )
        .await
}

pub async fn invalidate_session(cache: &dyn Cache, session_id: Uuid) -> Result<(), CacheError> {
    delete_key(cache, &session_cache_key(session_id)).await
}

pub async fn invalidate_user_sessions(cache: &dyn Cache, user_id: Uuid) -> Result<(), CacheError> {
    let key = generation_cache_key(user_id);
    cache.add(&key, b"0", GENERATION_CACHE_TTL_SECONDS).await?;
    match cache.increment(&key, 1).await? {
        Some(_) => Ok(()),
        None => cache.set(&key, b"1", GENERATION_CACHE_TTL_SECONDS).await,
    }
}

async fn delete_key(cache: &dyn Cache, key: &str) -> Result<(), CacheError> {
    cache.delete(key).await
}
