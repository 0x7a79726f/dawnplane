use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const ACCESS_TOKEN_TTL_SECONDS: u64 = 15 * 60;
pub const REFRESH_TOKEN_TTL_DAYS: i64 = 30;

#[derive(Debug, thiserror::Error)]
pub enum AuthenticationServiceError {
    #[error("JWT secret must be at least 32 bytes")]
    WeakSecret,
    #[error("password hashing task failed")]
    PasswordTask,
    #[error("password hashing failed: {0}")]
    PasswordHash(String),
    #[error("token generation failed")]
    TokenGeneration,
    #[error("system clock is before the Unix epoch")]
    Clock,
    #[error("JWT signing error: {0}")]
    TokenEncoding(#[from] jsonwebtoken::errors::Error),
}

#[derive(Clone)]
pub struct AuthenticationService {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
}

#[derive(Debug, Clone, Copy)]
pub struct AccessToken {
    pub user_id: Uuid,
    pub session_id: Uuid,
}

#[derive(Debug, Serialize, Deserialize)]
struct AccessClaims {
    sub: Uuid,
    sid: Uuid,
    iat: u64,
    exp: u64,
}

impl AuthenticationService {
    pub fn new(secret: &str) -> Result<Self, AuthenticationServiceError> {
        if secret.len() < 32 {
            return Err(AuthenticationServiceError::WeakSecret);
        }
        let bytes = secret.as_bytes();
        Ok(Self {
            encoding_key: EncodingKey::from_secret(bytes)?,
            decoding_key: DecodingKey::from_secret(bytes)?,
        })
    }

    pub fn issue_access_token(
        &self,
        user_id: Uuid,
        session_id: Uuid,
    ) -> Result<String, AuthenticationServiceError> {
        let issued_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| AuthenticationServiceError::Clock)?
            .as_secs();
        let claims = AccessClaims {
            sub: user_id,
            sid: session_id,
            iat: issued_at,
            exp: issued_at + ACCESS_TOKEN_TTL_SECONDS,
        };
        Ok(encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &self.encoding_key,
        )?)
    }

    pub fn verify_access_token(&self, token: &str) -> Option<AccessToken> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 0;
        validation.validate_aud = false;
        decode::<AccessClaims>(token, &self.decoding_key, &validation)
            .ok()
            .map(|data| AccessToken {
                user_id: data.claims.sub,
                session_id: data.claims.sid,
            })
    }

    pub async fn hash_password(
        &self,
        password: String,
    ) -> Result<String, AuthenticationServiceError> {
        tokio::task::spawn_blocking(move || {
            Argon2::default()
                .hash_password(password.as_bytes())
                .map(|hash| hash.to_string())
                .map_err(|error| AuthenticationServiceError::PasswordHash(error.to_string()))
        })
        .await
        .map_err(|_| AuthenticationServiceError::PasswordTask)?
    }

    pub async fn check_password(
        &self,
        password: String,
        hash: Option<String>,
    ) -> Result<bool, AuthenticationServiceError> {
        let Some(hash) = hash else {
            self.verify_password(password, dummy_password_hash().to_owned())
                .await?;
            return Ok(false);
        };
        self.verify_password(password, hash).await
    }

    async fn verify_password(
        &self,
        password: String,
        hash: String,
    ) -> Result<bool, AuthenticationServiceError> {
        tokio::task::spawn_blocking(move || {
            Ok(Argon2::default()
                .verify_password(password.as_bytes(), hash.as_str())
                .is_ok())
        })
        .await
        .map_err(|_| AuthenticationServiceError::PasswordTask)?
    }
}

pub fn generate_refresh_token() -> Result<String, AuthenticationServiceError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| AuthenticationServiceError::TokenGeneration)?;
    Ok(hex::encode(bytes))
}

pub fn hash_refresh_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn dummy_password_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| {
        Argon2::default()
            .hash_password(b"dawnplane-dummy-password")
            .map(|hash| hash.to_string())
            .unwrap_or_default()
    })
}
