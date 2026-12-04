//! Authentication, entirely server side: email/password (argon2id) and
//! Google / GitHub OAuth, with opaque DB-backed sessions.
//!
//! - [`current_user`]: the signed-in user for this request (memoized), from
//!   the session cookie and the `session` table. Banned users count as signed
//!   out.
//! - [`gate`]: what a page should show (sign-in, no access, admin UI). Also
//!   slides the session expiry, so it must run at the top of the page handler.
//! - [`require_admin`]: guard for every procedure and form route that touches
//!   admin data (they have their own HTTP endpoints and skip page guards).
//! - `POST /api/auth/sign-in` / `POST /api/auth/sign-out`: form posts that
//!   redirect back to `/`. Sign-in errors come back as `/?error=<code>`, the
//!   same convention the OAuth callbacks have always used.

pub mod oauth;
pub mod password;
pub mod sessions;

use serde::{Deserialize, Serialize};
use topcoat::{
  Result,
  context::{Cx, context, memoize},
  cookie::{Cookies, SameSite, cookie_store, cookies, time::Duration},
  router::{
    content::Form,
    error::{SeeOther, forbidden, internal_server_error, see_other, unauthorized},
    request::headers,
    route,
  },
  session,
};

use crate::entities::{account, user};
use crate::state::AppState;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

/// Provider id for email/password accounts.
pub const CREDENTIAL_PROVIDER: &str = "credential";
/// Role for new users (OAuth sign-up).
pub const DEFAULT_USER_ROLE: &str = "user";
/// Role required for the links admin UI.
pub const ADMIN_ROLE: &str = "admin";

pub type User = user::Model;

pub fn is_admin(user: &User) -> bool {
  user.role == ADMIN_ROLE
}

pub(crate) fn normalize_email(email: &str) -> Option<String> {
  let email = email.trim().to_lowercase();
  if email.is_empty() || !email.contains('@') || email.len() > 320 {
    return None;
  }
  Some(email)
}

fn state(cx: &Cx) -> &AppState {
  context::<AppState>(cx)
}

/// The signed-in user, or `None` when signed out. Cached for the request.
#[memoize(as_ref)]
pub async fn current_user(cx: &Cx) -> Result<Option<User>> {
  Ok(
    current_session(cx)
      .await?
      .as_ref()
      .map(|(_, user)| user.clone()),
  )
}

/// The request's valid session record and its (non-banned) user.
#[memoize(as_ref)]
async fn current_session(cx: &Cx) -> Result<Option<(crate::entities::session::Model, User)>> {
  let Some(hash) = session::token_hash(cx).await? else {
    return Ok(None);
  };
  let found = sessions::find(&state(cx).db, &hash).await.map_err(|e| {
    eprintln!("session lookup failed: {e}");
    internal_server_error(e)
  })?;
  Ok(found.filter(|(_, user)| !user.banned))
}

/// Who is looking at an admin page.
pub enum Gate<'a> {
  SignedOut,
  NoAccess(&'a User),
  Admin(&'a User),
}

/// Resolve the session for a page and slide its expiry. Pages render the
/// sign-in / no-access screens themselves instead of erroring.
///
/// Call at the top of the page handler: refreshing sets a cookie, which is
/// only possible before the response starts streaming.
pub async fn gate(cx: &Cx) -> Result<Gate<'_>> {
  if let Some((row, _)) = current_session(cx).await?.as_ref() {
    sessions::refresh_if_due(cx, &state(cx).db, row).await?;
  }
  Ok(match current_user(cx).await?.as_ref() {
    None => Gate::SignedOut,
    Some(user) if is_admin(user) => Gate::Admin(user),
    Some(user) => Gate::NoAccess(user),
  })
}

/// Guard for admin-only data: 401 when signed out, 403 for non-admins.
pub async fn require_admin(cx: &Cx) -> Result<&User> {
  let user = current_user(cx).await?.as_ref().ok_or_else(unauthorized)?;
  if !is_admin(user) {
    return Err(forbidden().into());
  }
  Ok(user)
}

/// Public origin of this request (`https://links.example.org`), as the browser
/// sees it. Vercel and local dev both send `Host`; Vercel adds
/// `X-Forwarded-Proto`.
pub fn public_origin(cx: &Cx) -> String {
  let headers = headers(cx);
  let header = |name: &str| {
    headers
      .get(name)
      .and_then(|v| v.to_str().ok())
      .map(|v| v.split(',').next().unwrap_or(v).trim().to_owned())
      .filter(|v| !v.is_empty())
  };
  let host = header("x-forwarded-host")
    .or_else(|| header("host"))
    .unwrap_or_else(|| "localhost".to_owned());
  let proto = header("x-forwarded-proto").unwrap_or_else(|| {
    if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
      "http".to_owned()
    } else {
      "https".to_owned()
    }
  });
  format!("{proto}://{host}")
}

/// `/?error=<code>`: the sign-in screen shows the code as a message.
pub(crate) fn error_redirect(code: &str) -> SeeOther {
  see_other(format!("/?error={}", urlencoding::encode(code)))
}

/// Human-readable form of an `?error=` code (`invalid_credentials` →
/// `invalid credentials`), as the old frontend displayed it.
pub fn error_message(code: &str) -> String {
  code.replace('_', " ")
}

// ---------------------------------------------------------------------------
// Email prefill after a failed password sign-in
// ---------------------------------------------------------------------------

const EMAIL_COOKIE: &str = "sign_in_email";

#[derive(Serialize, Deserialize)]
struct EmailPrefill(String);

fn email_jar(cx: &Cx) -> impl Cookies + '_ {
  cookies(cx)
    .default_path("/")
    .default_http_only(true)
    .default_same_site(SameSite::Lax)
    .default_max_age(Duration::minutes(5))
}

/// The email typed into the last failed sign-in, to refill the form.
pub fn email_prefill(cx: &Cx) -> String {
  match cookie_store::<EmailPrefill, _>(email_jar(cx), EMAIL_COOKIE).parse() {
    Ok(Some(store)) => store.read().0.clone(),
    _ => String::new(),
  }
}

// ---------------------------------------------------------------------------
// Form routes
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct SignInForm {
  email: String,
  password: String,
}

/// Check email + password. `Err(code)` for the `?error=` redirect.
async fn verify_password_sign_in(
  state: &AppState,
  form: &SignInForm,
) -> std::result::Result<User, &'static str> {
  let email = normalize_email(&form.email).ok_or("invalid_email")?;
  let db_error = |e: sea_orm::DbErr| {
    eprintln!("sign-in database error: {e}");
    "database_error"
  };
  let user = user::Entity::find()
    .filter(user::Column::Email.eq(&email))
    .one(&state.db)
    .await
    .map_err(db_error)?
    .ok_or("invalid_credentials")?;
  let credential = account::Entity::find()
    .filter(account::Column::UserId.eq(user.id.clone()))
    .filter(account::Column::ProviderId.eq(CREDENTIAL_PROVIDER))
    .one(&state.db)
    .await
    .map_err(db_error)?
    .ok_or("invalid_credentials")?;
  let hash = credential
    .password
    .as_deref()
    .ok_or("invalid_credentials")?;
  if !password::verify_password(&form.password, hash) {
    return Err("invalid_credentials");
  }
  if user.banned {
    return Err("account_banned");
  }
  Ok(user)
}

/// `POST /api/auth/sign-in` (form: `email`, `password`).
#[route(POST "/api/auth/sign-in")]
pub async fn sign_in(cx: &Cx, Form(form): Form<SignInForm>) -> Result<SeeOther> {
  let state = state(cx);
  let prefill = cookie_store::<EmailPrefill, _>(email_jar(cx), EMAIL_COOKIE);
  match verify_password_sign_in(state, &form).await {
    Ok(user) => {
      prefill.remove();
      sessions::create(cx, &state.db, &user.id).await?;
      Ok(see_other("/"))
    }
    Err(code) => {
      let email: String = form.email.trim().chars().take(320).collect();
      if let Err(e) = prefill.set(EmailPrefill(email)).commit() {
        eprintln!("could not store sign-in email: {e}");
      }
      Ok(error_redirect(code))
    }
  }
}

/// `POST /api/auth/sign-out`: end the session and return home.
#[route(POST "/api/auth/sign-out")]
pub async fn sign_out(cx: &Cx) -> Result<SeeOther> {
  sessions::stop(cx, &state(cx).db).await?;
  Ok(see_other("/"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn email_normalization() {
    assert_eq!(
      normalize_email("  Admin@Example.org ").as_deref(),
      Some("admin@example.org")
    );
    assert!(normalize_email("nope").is_none());
    assert!(normalize_email("   ").is_none());
  }

  #[test]
  fn error_codes_read_as_text() {
    assert_eq!(error_message("invalid_credentials"), "invalid credentials");
  }
}
