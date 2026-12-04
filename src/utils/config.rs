//! Environment-driven configuration held in [`AppState`](crate::state::AppState).
//!
//! - `JWT_SECRET` (required): derives the cookie [`Key`] that encrypts the
//!   OAuth state cookie. The name predates the move to server-side sessions
//!   and is kept so existing deployments need no env changes.
//! - `AUTH_BASE_URL` (or `FRONTEND_URL`): origin used for OAuth callback URLs.
//!   Optional; the request's own origin is used when unset.
//! - `GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET`, `GITHUB_CLIENT_ID` /
//!   `GITHUB_CLIENT_SECRET`: a provider is enabled only when both are set.

use sha2::{Digest, Sha512};
use topcoat::cookie::Key;

/// OAuth app credentials for one provider.
#[derive(Clone, Debug)]
pub struct OAuthApp {
  pub client_id: String,
  pub client_secret: String,
}

#[derive(Clone)]
pub struct EnvConfig {
  /// Key for private (encrypted) cookies. Also registered in the router context.
  pub cookie_key: Key,
  /// Public origin serving `/api/auth/callback/*`, without a trailing slash.
  pub auth_base_url: Option<String>,
  pub google: Option<OAuthApp>,
  pub github: Option<OAuthApp>,
}

fn optional_var(name: &str) -> Option<String> {
  std::env::var(name)
    .ok()
    .map(|v| v.trim().to_owned())
    .filter(|v| !v.is_empty())
}

fn oauth_app(id_var: &str, secret_var: &str) -> Option<OAuthApp> {
  Some(OAuthApp {
    client_id: optional_var(id_var)?,
    client_secret: optional_var(secret_var)?,
  })
}

fn http_origin(name: &str, raw: &str) -> Result<String, String> {
  if raw.starts_with("http://") || raw.starts_with("https://") {
    Ok(raw.trim_end_matches('/').to_owned())
  } else {
    Err(format!("{name} must be an http(s) URL"))
  }
}

/// Derive the 64-byte cookie key from an arbitrary-length secret.
pub fn derive_cookie_key(secret: &str) -> Key {
  let digest = Sha512::new()
    .chain_update(b"links_tool/cookie-key/v1:")
    .chain_update(secret.as_bytes())
    .finalize();
  Key::from(digest.as_slice())
}

impl EnvConfig {
  pub fn from_env() -> Result<Self, String> {
    let secret = optional_var("JWT_SECRET")
      .ok_or_else(|| "JWT_SECRET must be set: missing environment variable".to_owned())?;
    let auth_base_url = match optional_var("AUTH_BASE_URL").or_else(|| optional_var("FRONTEND_URL"))
    {
      Some(raw) => Some(http_origin("AUTH_BASE_URL", &raw)?),
      None => None,
    };
    Ok(Self {
      cookie_key: derive_cookie_key(&secret),
      auth_base_url,
      google: oauth_app("GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET"),
      github: oauth_app("GITHUB_CLIENT_ID", "GITHUB_CLIENT_SECRET"),
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn cookie_key_is_deterministic() {
    let a = derive_cookie_key("secret");
    let b = derive_cookie_key("secret");
    let c = derive_cookie_key("other");
    assert_eq!(a.master(), b.master());
    assert_ne!(a.master(), c.master());
  }

  #[test]
  fn origins_are_validated() {
    assert_eq!(
      http_origin("X", "https://links.example.org/").unwrap(),
      "https://links.example.org"
    );
    assert!(http_origin("X", "links.example.org").is_err());
  }
}
