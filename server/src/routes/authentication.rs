use axum::Router;
use axum::extract::{FromRequestParts, Query, State};
use axum::http::header::{AUTHORIZATION, COOKIE, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::Deserialize;

use crate::application::session_cache::get_authenticated_user;
use crate::application::{ApplicationState, REFRESH_TOKEN_TTL_DAYS};
use crate::models::{
    LogoutRequest, RefreshRequest, SessionResponse, SignInRequest, SignUpRequest, User,
};
use crate::operations::{self, ErrorCode, OperationError};

use super::error::{ApiError, ApiJson as Json, ApiSuccess, OptionalApiJson, ok};

const REFRESH_COOKIE: &str = "dawnplane_refresh_token";
const REFRESH_COOKIE_PATH: &str = "/api/authentication";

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

#[derive(Debug, Deserialize)]
struct AuthQuery {
    web: Option<String>,
}

impl AuthQuery {
    fn wants_cookie(&self) -> bool {
        self.web.as_deref() == Some("true")
    }
}

async fn signup(
    State(state): State<ApplicationState>,
    Query(query): Query<AuthQuery>,
    Json(request): Json<SignUpRequest>,
) -> Result<Response, ApiError> {
    let session = operations::signup(&state.pool, &state.authentication, request).await?;
    let status = StatusCode::CREATED;
    if query.wants_cookie() {
        return session_cookie_response(status, session);
    }
    Ok((status, ok(session)).into_response())
}

async fn signin(
    State(state): State<ApplicationState>,
    Query(query): Query<AuthQuery>,
    Json(request): Json<SignInRequest>,
) -> Result<Response, ApiError> {
    let session = operations::signin(&state.pool, &state.authentication, request).await?;
    if query.wants_cookie() {
        return session_cookie_response(StatusCode::OK, session);
    }
    Ok(ok(session).into_response())
}

async fn refresh(
    State(state): State<ApplicationState>,
    Query(query): Query<AuthQuery>,
    headers: HeaderMap,
    OptionalApiJson(mut request): OptionalApiJson<RefreshRequest>,
) -> Result<Response, ApiError> {
    let used_cookie = request.refresh_token.as_deref().is_none_or(str::is_empty)
        && cookie_value(&headers, REFRESH_COOKIE).is_some();
    if request.refresh_token.as_deref().is_none_or(str::is_empty) {
        request.refresh_token = cookie_value(&headers, REFRESH_COOKIE);
    }
    let tokens = match operations::refresh(
        &state.pool,
        &state.authentication,
        state.cache.as_ref(),
        request,
    )
    .await
    {
        Ok(tokens) => tokens,
        Err(error) => {
            if used_cookie && matches!(&error, OperationError::Unauthorized { .. }) {
                return Ok(with_cleared_cookie(
                    ApiError::Operation(error).into_response(),
                ));
            }
            return Err(error.into());
        }
    };
    if query.wants_cookie() {
        let mut tokens = tokens;
        let token = tokens
            .refresh_token
            .take()
            .ok_or(ApiError::Operation(OperationError::Internal))?;
        return Ok(with_cookie(
            StatusCode::OK,
            refresh_cookie(&token),
            ok(tokens),
        ));
    }
    Ok(ok(tokens).into_response())
}

async fn logout(
    State(state): State<ApplicationState>,
    Query(query): Query<AuthQuery>,
    headers: HeaderMap,
    OptionalApiJson(mut request): OptionalApiJson<LogoutRequest>,
) -> Result<Response, ApiError> {
    let used_cookie = if request.refresh_token.as_deref().is_none_or(str::is_empty) {
        let cookie = cookie_value(&headers, REFRESH_COOKIE);
        request.refresh_token = cookie.clone();
        cookie.is_some()
    } else {
        false
    };
    operations::logout(&state.pool, state.cache.as_ref(), request).await?;
    if query.wants_cookie() || used_cookie {
        return Ok(with_cleared_cookie(StatusCode::NO_CONTENT.into_response()));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn me(AuthenticatedUser(user): AuthenticatedUser) -> ApiSuccess<User> {
    ok(user)
}

fn session_cookie_response(
    status: StatusCode,
    mut session: SessionResponse,
) -> Result<Response, ApiError> {
    let token = session
        .tokens
        .refresh_token
        .take()
        .ok_or(ApiError::Operation(OperationError::Internal))?;
    Ok(with_cookie(status, refresh_cookie(&token), ok(session)))
}

fn with_cookie<T: serde::Serialize>(
    status: StatusCode,
    cookie: String,
    body: ApiSuccess<T>,
) -> Response {
    let mut headers = HeaderMap::new();
    headers.append(
        SET_COOKIE,
        HeaderValue::from_str(&cookie).expect("refresh cookie is a valid header value"),
    );
    (status, headers, body).into_response()
}

fn with_cleared_cookie(mut response: Response) -> Response {
    response.headers_mut().append(
        SET_COOKIE,
        HeaderValue::from_str(&clear_refresh_cookie())
            .expect("clear refresh cookie is a valid header value"),
    );
    response
}

fn refresh_cookie(token: &str) -> String {
    let max_age = REFRESH_TOKEN_TTL_DAYS * 24 * 60 * 60;
    format!(
        "{REFRESH_COOKIE}={token}; Path={REFRESH_COOKIE_PATH}; HttpOnly; SameSite=Lax; Max-Age={max_age}"
    )
}

fn clear_refresh_cookie() -> String {
    format!("{REFRESH_COOKIE}=; Path={REFRESH_COOKIE_PATH}; HttpOnly; SameSite=Lax; Max-Age=0")
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|part| {
            let (key, value) = part.trim().split_once('=')?;
            (key.trim() == name).then(|| value.trim().to_owned())
        })
        .next()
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
    ApiError::Operation(OperationError::Unauthorized {
        code: ErrorCode::InvalidAccessToken,
        message: "invalid or expired access token",
    })
}
