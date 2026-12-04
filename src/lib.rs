//! links_tool: short links (`/{id}`, `/{id}/{num}` redirects) plus an admin
//! UI, one Topcoat app.
//!
//! - [`app`]: the module-routed pages (`/`) and public redirects.
//! - [`features`]: server-side logic (auth, links, redirects, theme), called
//!   from pages, procedures and form routes.
//! - [`views`]: page bodies and their procedures.
//! - [`components`]: Topcoat UI components (copied in by `topcoat ui add`) plus
//!   a few app-specific ones.
//! - [`entities`] / [`utils`]: SeaORM models and infrastructure (DB, config).

pub mod app;
pub mod components;
pub mod entities;
pub mod features;
pub mod state;
pub mod utils;
pub mod views;

pub use app::{AssetSource, init_state, router};
