//! Auth via the shared Better Auth server (`PUBLIC_BETTER_AUTH_URL`).
//!
//! The browser signs in on the auth server directly; its session cookie is shared across
//! subdomains. Protected routes forward the request's `Cookie` header to
//! `GET {PUBLIC_BETTER_AUTH_URL}/api/auth/get-session` to resolve the user.

mod admin;
mod session;

pub use admin::{insert_auth_info, require_admin};
pub use session::{AuthUser, AuthUserInner, ErrorBody, load_auth_url};

/// Role required for link management API and admin UI (auth-server `user.role`).
pub const ADMIN_ROLE: &str = "admin";
