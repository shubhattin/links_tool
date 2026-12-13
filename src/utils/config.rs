//! Environment-driven configuration held in [`AppState`](crate::state::AppState).
//!
//! - `PUBLIC_BETTER_AUTH_URL` (required): base URL of the shared Better Auth server
//!   (e.g. `https://auth.shubhattin.in`). Sessions are resolved there.

#[derive(Clone, Debug)]
pub struct EnvConfig {
  /// Shared auth server origin, without a trailing slash.
  pub auth_url: String,
}

fn optional_var(name: &str) -> Option<String> {
  std::env::var(name)
    .ok()
    .map(|v| v.trim().to_owned())
    .filter(|v| !v.is_empty())
}

fn http_origin(name: &str, raw: &str) -> Result<String, String> {
  if raw.starts_with("http://") || raw.starts_with("https://") {
    Ok(raw.trim_end_matches('/').to_owned())
  } else {
    Err(format!("{name} must be an http(s) URL"))
  }
}

impl EnvConfig {
  pub fn from_env() -> Result<Self, String> {
    let raw = optional_var("PUBLIC_BETTER_AUTH_URL").ok_or_else(|| {
      "PUBLIC_BETTER_AUTH_URL must be set: missing environment variable".to_owned()
    })?;
    Ok(Self {
      auth_url: http_origin("PUBLIC_BETTER_AUTH_URL", &raw)?,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn origins_are_validated() {
    assert_eq!(
      http_origin("X", "https://auth.example.org/").unwrap(),
      "https://auth.example.org"
    );
    assert!(http_origin("X", "auth.example.org").is_err());
  }
}
