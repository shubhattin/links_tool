use crate::db::DbPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub db: DbPool,
    /// Shared auth server base URL (`PUBLIC_BETTER_AUTH_URL`, no trailing slash).
    pub auth_url: Arc<str>,
    /// Reused HTTP client for session lookups on the auth server.
    pub http: reqwest::Client,
}
