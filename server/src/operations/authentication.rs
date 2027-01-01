use chrono::{Duration, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::ErrorCode;
use crate::application::session_cache::{invalidate_session, invalidate_user_sessions};
use crate::application::{
    ACCESS_TOKEN_TTL_SECONDS, AuthenticationService, AuthenticationServiceError, Cache,
    REFRESH_TOKEN_TTL_DAYS, generate_refresh_token, hash_refresh_token,
};
use crate::infrastructure::postgres::{actors, credentials, refresh_tokens, users};
use crate::models::{
    ActorKind, LogoutRequest, RefreshRequest, SessionResponse, SignInRequest, SignUpRequest,
    TokenResponse, validate_email, validate_password, validate_user,
};

use super::error::{OperationError, is_unique_violation};

pub async fn signup(
    pool: &PgPool,
    authentication: &AuthenticationService,
    request: SignUpRequest,
) -> Result<SessionResponse, OperationError> {
    let name = request.name.trim();
    let email = normalize_email(&request.email);
    validate_user(name, &email)?;
    validate_email(&email)?;
    validate_password(&request.password)?;
    let password_hash = authentication.hash_password(request.password).await?;
    let mut tx = pool.begin().await?;
    let actor_id = Uuid::new_v4();
    actors::create(&mut *tx, actor_id, ActorKind::Human).await?;
    let user = users::create(&mut *tx, Uuid::new_v4(), actor_id, &email, name)
        .await
        .map_err(|error| {
            if is_unique_violation(&error) {
                OperationError::Conflict {
                    code: ErrorCode::EmailAlreadyExists,
                    message: "email already exists",
                }
            } else {
                OperationError::Database(error)
            }
        })?;
    credentials::create(&mut *tx, user.id, &password_hash).await?;
    let tokens = issue_token_pair(&mut tx, authentication, user.id).await?;
    tx.commit().await?;
    Ok(SessionResponse { user, tokens })
}

pub async fn signin(
    pool: &PgPool,
    authentication: &AuthenticationService,
    request: SignInRequest,
) -> Result<SessionResponse, OperationError> {
    if request.email.trim().is_empty() || request.password.is_empty() {
        return Err(invalid_credentials());
    }
    let email = normalize_email(&request.email);
    let user = users::get_by_email(pool, &email).await?;
    let password_hash = match &user {
        Some(user) => credentials::get_password_hash(pool, user.id).await?,
        None => None,
    };
    let valid = authentication
        .check_password(request.password, password_hash)
        .await?;
    let Some(user) = user else {
        return Err(invalid_credentials());
    };
    if !valid {
        return Err(invalid_credentials());
    }
    let mut tx = pool.begin().await?;
    let tokens = issue_token_pair(&mut tx, authentication, user.id).await?;
    tx.commit().await?;
    Ok(SessionResponse { user, tokens })
}

pub async fn refresh(
    pool: &PgPool,
    authentication: &AuthenticationService,
    cache: &dyn Cache,
    request: RefreshRequest,
) -> Result<TokenResponse, OperationError> {
    let Some(refresh_token) = request.refresh_token.filter(|token| !token.is_empty()) else {
        return Err(invalid_credentials());
    };
    let token_hash = hash_refresh_token(&refresh_token);
    let mut tx = pool.begin().await?;
    let Some(token) = refresh_tokens::get_by_hash_for_update(&mut *tx, &token_hash).await? else {
        return Err(invalid_credentials());
    };
    if token.revoked_at.is_some() {
        refresh_tokens::revoke_all_for_user(&mut *tx, token.user_id).await?;
        tx.commit().await?;
        invalidate_user_sessions(cache, token.user_id).await?;
        return Err(invalid_credentials());
    }
    if token.expires_at <= Utc::now() {
        refresh_tokens::revoke(&mut *tx, token.id).await?;
        tx.commit().await?;
        invalidate_session(cache, token.id).await?;
        return Err(invalid_credentials());
    }
    refresh_tokens::revoke(&mut *tx, token.id).await?;
    let tokens = issue_token_pair(&mut tx, authentication, token.user_id).await?;
    tx.commit().await?;
    invalidate_session(cache, token.id).await?;
    Ok(tokens)
}

pub async fn logout(
    pool: &PgPool,
    cache: &dyn Cache,
    request: LogoutRequest,
) -> Result<(), OperationError> {
    let Some(refresh_token) = request.refresh_token.filter(|token| !token.is_empty()) else {
        return Ok(());
    };
    let token_hash = hash_refresh_token(&refresh_token);
    if let Some(session_id) = refresh_tokens::revoke_by_hash(pool, &token_hash).await? {
        invalidate_session(cache, session_id).await?;
    }
    Ok(())
}

async fn issue_token_pair(
    executor: &mut PgConnection,
    authentication: &AuthenticationService,
    user_id: Uuid,
) -> Result<TokenResponse, OperationError> {
    let refresh_token = generate_refresh_token()?;
    let token_hash = hash_refresh_token(&refresh_token);
    let expires_at = Utc::now() + Duration::days(REFRESH_TOKEN_TTL_DAYS);
    let session_id = Uuid::new_v4();
    refresh_tokens::create(&mut *executor, session_id, user_id, &token_hash, expires_at).await?;
    let access_token = authentication.issue_access_token(user_id, session_id)?;
    Ok(TokenResponse {
        access_token,
        refresh_token: Some(refresh_token),
        token_type: "Bearer",
        expires_in: ACCESS_TOKEN_TTL_SECONDS,
    })
}

fn normalize_email(email: &str) -> String {
    email.trim().to_ascii_lowercase()
}

fn invalid_credentials() -> OperationError {
    OperationError::Unauthorized {
        code: ErrorCode::InvalidCredentials,
        message: "invalid email, password, or refresh token",
    }
}

impl From<AuthenticationServiceError> for OperationError {
    fn from(error: AuthenticationServiceError) -> Self {
        tracing::error!(%error, "authentication failed");
        OperationError::Internal
    }
}
