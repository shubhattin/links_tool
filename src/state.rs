//! Shared application state, stored in the router context (`context::<AppState>(cx)`).
//!
//! - `db`: SeaORM Postgres pool.
//! - `config`: validated env config ([`crate::utils::config::EnvConfig`]).
//! - `http`: reused HTTP client for calls to the shared auth server.

use crate::utils::config::EnvConfig;
use crate::utils::db::DbPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
  pub db: DbPool,
  pub config: Arc<EnvConfig>,
  pub http: reqwest::Client,
}
