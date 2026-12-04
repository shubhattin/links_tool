//! Public short-link redirects, unchanged from the axum version:
//!
//! - `GET /{id}`: the link must not contain `{0}`.
//! - `GET /{id}/{num}`: the link must contain `{0}`, which is replaced by
//!   `num` left-padded with zeros to `prefix_zeros` digits.
//!
//! A hit is `302 Found` with only a `Location` header. Every miss is HTTP 200
//! with a JSON body `{"detail": "..."}` ("Wrong URL", "Link Not Found",
//! "Link Disabled"); database errors are an empty 500.

use sea_orm::{DbErr, EntityTrait};
use serde::Serialize;
use topcoat::router::{Body, response::Response};

use crate::entities::links;
use crate::state::AppState;

#[derive(Serialize)]
struct DetailResponse<'a> {
  detail: &'a str,
}

async fn lookup(state: &AppState, id: &str) -> Result<Option<links::Model>, DbErr> {
  links::Entity::find_by_id(id).one(&state.db).await
}

/// `GET /{id}`.
pub async fn by_name(state: &AppState, name: &str) -> Response {
  if name.is_empty() {
    return json_detail("Wrong URL");
  }
  match lookup(state, name).await {
    // Name-only route: the template must not use `{0}`.
    Ok(Some(row)) if row.link.contains("{0}") => json_detail("Link Not Found"),
    Ok(Some(row)) => redirect_response(&row, 0.0),
    Ok(None) => json_detail("Link Not Found"),
    Err(e) => internal_error(name, &e),
  }
}

/// `GET /{id}/{num}`.
pub async fn by_name_num(state: &AppState, name: &str, num: &str) -> Response {
  if name.is_empty() {
    return json_detail("Wrong URL");
  }
  let num = match num.parse::<f64>() {
    Ok(n) if n.is_finite() => n,
    _ => return json_detail("Wrong URL"),
  };
  match lookup(state, name).await {
    // Numeric route: the template must include `{0}`.
    Ok(Some(row)) if !row.link.contains("{0}") => json_detail("Link Not Found"),
    Ok(Some(row)) => redirect_response(&row, num),
    Ok(None) => json_detail("Link Not Found"),
    Err(e) => internal_error(name, &e),
  }
}

fn internal_error(name: &str, e: &DbErr) -> Response {
  eprintln!("redirect lookup failed for '{name}': {e}");
  status_only(http::StatusCode::INTERNAL_SERVER_ERROR)
}

fn status_only(status: http::StatusCode) -> Response {
  let mut response = Response::new(Body::empty());
  *response.status_mut() = status;
  response
}

/// JSON error body with HTTP 200 (kept from the SvelteKit `JSONResponse` days).
fn json_detail(detail: &str) -> Response {
  let body = serde_json::to_string(&DetailResponse { detail }).unwrap_or_default();
  let mut response = Response::new(Body::from(body));
  response.headers_mut().insert(
    http::header::CONTENT_TYPE,
    http::HeaderValue::from_static("application/json"),
  );
  response
}

/// `302 Found` to the expanded link, or a JSON miss when the link is disabled.
fn redirect_response(row: &links::Model, num: f64) -> Response {
  if !row.enabled {
    return json_detail("Link Disabled");
  }
  let replacement = format_substitution(row.prefix_zeros, num);
  let expanded = row.link.replacen("{0}", &replacement, 1);
  match http::HeaderValue::try_from(expanded) {
    Ok(location) => {
      let mut response = status_only(http::StatusCode::FOUND);
      response
        .headers_mut()
        .insert(http::header::LOCATION, location);
      response
    }
    Err(_) => status_only(http::StatusCode::INTERNAL_SERVER_ERROR),
  }
}

/// `num` as JavaScript's `Number.prototype.toString()` prints it, left-padded
/// with zeros to `prefix_zeros` characters.
fn format_substitution(prefix_zeros: i32, num: f64) -> String {
  let num_str = if !num.is_finite() {
    String::new()
  } else {
    let i = num as i64;
    if num.fract() == 0.0 && (i as f64) == num {
      format!("{i}")
    } else {
      format!("{num}")
    }
  };
  let pad_len = (prefix_zeros as isize - num_str.len() as isize).max(0) as usize;
  format!("{}{}", "0".repeat(pad_len), num_str)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn substitution_matches_padding_rule() {
    assert_eq!(format_substitution(5, 42.0), "00042");
    assert_eq!(format_substitution(0, 42.0), "42");
    assert_eq!(format_substitution(4, 1.25), "1.25");
    assert_eq!(format_substitution(6, 1.25), "001.25");
  }

  #[test]
  fn misses_are_json_200() {
    let response = json_detail("Link Not Found");
    assert_eq!(response.status(), http::StatusCode::OK);
    assert_eq!(
      response.headers()[http::header::CONTENT_TYPE],
      "application/json"
    );
  }

  fn row(link: &str, enabled: bool, prefix_zeros: i32) -> links::Model {
    links::Model {
      id: "x".to_owned(),
      enabled,
      link: link.to_owned(),
      prefix_zeros,
      name: None,
    }
  }

  #[test]
  fn redirects_are_302_with_location() {
    let response = redirect_response(&row("https://x.org/{0}.html", true, 3), 7.0);
    assert_eq!(response.status(), http::StatusCode::FOUND);
    assert_eq!(
      response.headers()[http::header::LOCATION],
      "https://x.org/007.html"
    );
    assert!(
      response
        .headers()
        .get(http::header::CACHE_CONTROL)
        .is_none()
    );
  }

  #[test]
  fn disabled_links_are_json() {
    let response = redirect_response(&row("https://x.org", false, 0), 0.0);
    assert_eq!(response.status(), http::StatusCode::OK);
  }
}
