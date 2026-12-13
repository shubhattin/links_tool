use crate::state::AppState;
use axum::http::HeaderMap;
use axum::http::header::COOKIE;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;

/// Shared auth payload (one allocation per request).
#[derive(Debug)]
#[allow(dead_code)]
pub struct AuthUserInner {
    pub user_id: String,
    pub role: String,
}

/// Authenticated caller. Cheap to clone (`Arc` bump); inserted by [`crate::auth::insert_auth_info`].
#[derive(Clone, Debug)]
pub struct AuthUser(pub Arc<AuthUserInner>);

impl std::ops::Deref for AuthUser {
    type Target = AuthUserInner;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: String,
}

/// Base URL of the shared auth server, e.g. `https://auth.shubhattin.in`.
pub fn load_auth_url() -> Result<Arc<str>, String> {
    let url = std::env::var("PUBLIC_BETTER_AUTH_URL")
        .map_err(|_| "PUBLIC_BETTER_AUTH_URL must be set".to_string())?;
    let url = url.trim().trim_end_matches('/');
    if url.is_empty() {
        return Err("PUBLIC_BETTER_AUTH_URL must not be empty".into());
    }
    Ok(Arc::from(url))
}

/// Subset of Better Auth's `/api/auth/get-session` response we rely on.
#[derive(Debug, Deserialize)]
struct SessionPayload {
    user: SessionUser,
}

#[derive(Debug, Deserialize)]
struct SessionUser {
    id: String,
    role: Option<String>,
    banned: Option<bool>,
}

pub(crate) enum SessionError {
    Unauthenticated,
    Banned,
    Upstream,
}

/// Resolve the caller by forwarding their cookies to the auth server.
pub(crate) async fn fetch_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthUserInner, SessionError> {
    let Some(cookie) = headers.get(COOKIE).and_then(|v| v.to_str().ok()) else {
        return Err(SessionError::Unauthenticated);
    };
    let response = state
        .http
        .get(format!("{}/api/auth/get-session", state.auth_url))
        .header(COOKIE, cookie)
        .send()
        .await
        .map_err(|_| SessionError::Upstream)?;
    if !response.status().is_success() {
        return Err(SessionError::Upstream);
    }
    // Better Auth answers `null` when there is no valid session.
    let payload: Option<SessionPayload> =
        response.json().await.map_err(|_| SessionError::Upstream)?;
    let Some(SessionPayload { user }) = payload else {
        return Err(SessionError::Unauthenticated);
    };
    if user.banned.unwrap_or(false) {
        return Err(SessionError::Banned);
    }
    Ok(AuthUserInner {
        user_id: user.id,
        role: user.role.unwrap_or_default(),
    })
}
