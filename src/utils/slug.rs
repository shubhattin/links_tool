//! Short-link ids: the first path segment of `/{id}` and `/{id}/{num}`.
//!
//! Ids are case-sensitive, 1–20 characters (the `links.id` column is
//! `varchar(20)`). They can't contain characters that would split or end the
//! path (`/`, `\`, `?`, `#`) or whitespace, and can't be a path the app owns.

pub const ID_MAX_CHARS: usize = 20;

/// Top-level path segments owned by the app (compared case-insensitively):
/// form endpoints, procedures and OAuth (`/api/*`), Topcoat's runtime and
/// assets (`/_topcoat/*`), and the static files in `public/`.
///
/// Every new top-level page or route must be added here, or a short link
/// could shadow it.
pub const RESERVED: &[&str] = &["api", "_topcoat", "favicon.ico", "robots.txt"];

/// Validate a user-chosen id (already trimmed); returns the error message on failure.
pub fn validate_id(id: &str) -> Result<(), String> {
  let len = id.chars().count();
  if len == 0 || len > ID_MAX_CHARS {
    return Err(format!("ID must be 1–{ID_MAX_CHARS} characters"));
  }
  if id
    .chars()
    .any(|c| matches!(c, '/' | '\\' | '?' | '#') || c.is_whitespace() || c.is_control())
  {
    return Err("ID can't contain spaces or any of / \\ ? #".to_owned());
  }
  if id == "." || id == ".." {
    return Err(format!("ID '{id}' is not allowed"));
  }
  if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(id)) {
    return Err(format!("ID '{id}' is reserved"));
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn accepts_existing_style_ids() {
    for ok in [
      "yt",
      "my-Link_2",
      "gita",
      "x",
      "a.b",
      "नमस्ते",
      &"x".repeat(20),
    ] {
      assert!(validate_id(ok).is_ok(), "{ok} should be accepted");
    }
  }

  #[test]
  fn rejects_bad_ids() {
    for bad in [
      "",
      "a/b",
      "a b",
      "a?b",
      "a#b",
      "a\\b",
      ".",
      "..",
      "api",
      "API",
      "_topcoat",
      "favicon.ico",
      "Robots.txt",
      &"x".repeat(21),
    ] {
      assert!(validate_id(bad).is_err(), "{bad} should be rejected");
    }
  }
}
