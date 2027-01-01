use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::application::ApplicationState;
use crate::application::session_cache::get_authenticated_user;
use crate::models::{
    LogoutRequest, RefreshRequest, SessionResponse, SignInRequest, SignUpRequest, TokenResponse,
    User,
};
use crate::operations::{self, OperationError};

use super::error::ApiError;

pub fn router() -> Router<ApplicationState> {
    Router::new()
        .route("/api/authentication/signup", post(signup))
        .route("/api/authentication/login", post(signin))
        .route("/api/authentication/refresh", post(refresh))
        .route("/api/authentication/logout", post(logout))
        .route("/api/authentication/me", get(me))
}

pub(super) struct AuthenticatedUser(pub User);

impl FromRequestParts<ApplicationState> for AuthenticatedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ApplicationState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts).ok_or_else(unauthorized)?;
        let access_token = state
            .authentication
            .verify_access_token(token)
            .ok_or_else(unauthorized)?;
        let user = get_authenticated_user(
            &state.pool,
            state.cache.as_ref(),
            access_token.session_id,
            access_token.user_id,
        )
        .await?
        .ok_or_else(unauthorized)?;
        Ok(Self(user))
    }
}

async fn signup(
    State(state): State<ApplicationState>,
    Json(request): Json<SignUpRequest>,
) -> Result<(StatusCode, Json<SessionResponse>), ApiError> {
    let session = operations::signup(&state.pool, &state.authentication, request).await?;
    Ok((StatusCode::CREATED, Json(session)))
}

async fn signin(
    State(state): State<ApplicationState>,
    Json(request): Json<SignInRequest>,
) -> Result<Json<SessionResponse>, ApiError> {
    Ok(Json(
        operations::signin(&state.pool, &state.authentication, request).await?,
    ))
}

async fn refresh(
    State(state): State<ApplicationState>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<TokenResponse>, ApiError> {
    Ok(Json(
        operations::refresh(
            &state.pool,
            &state.authentication,
            state.cache.as_ref(),
            request,
        )
        .await?,
    ))
}

async fn logout(
    State(state): State<ApplicationState>,
    Json(request): Json<LogoutRequest>,
) -> Result<StatusCode, ApiError> {
    operations::logout(&state.pool, state.cache.as_ref(), request).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(AuthenticatedUser(user): AuthenticatedUser) -> Json<User> {
    Json(user)
}

fn bearer_token(parts: &Parts) -> Option<&str> {
    let header = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") || token.is_empty() {
        return None;
    }
    Some(token.trim())
}

fn unauthorized() -> ApiError {
    ApiError::Operation(OperationError::Unauthorized(
        "invalid or expired access token".into(),
    ))
}
