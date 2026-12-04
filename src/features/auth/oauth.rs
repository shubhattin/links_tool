//! Google (OpenID Connect) and GitHub (OAuth2) sign-in, authorization code +
//! PKCE. The paths are unchanged from the axum version because the callback
//! URLs are registered with the providers:
//!
//! - `GET /api/auth/{google,github}`: store the CSRF state / PKCE verifier /
//!   nonce in an encrypted cookie (`oauth_ctx`, `Path=/api/auth`, 10 minutes)
//!   and redirect to the provider.
//! - `GET /api/auth/callback/{google,github}`: verify the state, exchange the
//!   code, find or create the user, start a session and redirect to `/`.
//!   Failures redirect to `/?error=<code>`.

mod github;
mod google;
mod link;

use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use topcoat::{
  Result,
  context::{Cx, context},
  cookie::{Cookies, SameSite, cookie_store, private_cookies, time},
  router::{
    error::{SeeOther, see_other},
    query_params, route,
  },
};

use self::link::{LinkError, find_or_link_user};
use super::{error_redirect, public_origin, sessions};
use crate::state::AppState;
use crate::utils::config::OAuthApp;

const PENDING_COOKIE: &str = "oauth_ctx";
const PENDING_MAX_AGE_SECS: i64 = 600;

static HTTP: OnceLock<reqwest::Client> = OnceLock::new();

/// HTTP client for provider calls (no redirects, as the oauth2 crate requires).
fn http_client() -> &'static reqwest::Client {
  HTTP.get_or_init(|| {
    reqwest::Client::builder()
      .redirect(reqwest::redirect::Policy::none())
      .connect_timeout(Duration::from_secs(10))
      .timeout(Duration::from_secs(30))
      .build()
      .expect("reqwest client")
  })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
  Google,
  Github,
}

impl Provider {
  pub fn slug(self) -> &'static str {
    match self {
      Self::Google => link::GOOGLE_PROVIDER,
      Self::Github => link::GITHUB_PROVIDER,
    }
  }

  fn app(self, state: &AppState) -> Option<&OAuthApp> {
    match self {
      Self::Google => state.config.google.as_ref(),
      Self::Github => state.config.github.as_ref(),
    }
  }
}

/// Providers with credentials configured (shown on the sign-in screen).
pub fn enabled_providers(cx: &Cx) -> Vec<Provider> {
  let state = context::<AppState>(cx);
  [Provider::Google, Provider::Github]
    .into_iter()
    .filter(|p| p.app(state).is_some())
    .collect()
}

/// Credentials plus the callback URL registered for them.
pub struct ProviderConfig<'a> {
  pub app: &'a OAuthApp,
  pub callback_url: String,
}

fn provider_config(cx: &Cx, provider: Provider) -> Option<ProviderConfig<'_>> {
  let state = context::<AppState>(cx);
  let base = state
    .config
    .auth_base_url
    .clone()
    .unwrap_or_else(|| public_origin(cx));
  Some(ProviderConfig {
    app: provider.app(state)?,
    callback_url: format!("{base}/api/auth/callback/{}", provider.slug()),
  })
}

/// What the callback needs from the start of the flow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthPending {
  pub state: String,
  pub pkce_verifier: String,
  pub provider: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub nonce: Option<String>,
  /// Unix seconds; the cookie's `Max-Age` is a hint, this is enforced.
  pub exp: i64,
}

fn unix_now() -> i64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_secs() as i64)
    .unwrap_or_default()
}

pub fn new_pending(
  provider: &str,
  state: String,
  pkce_verifier: String,
  nonce: Option<String>,
) -> OAuthPending {
  OAuthPending {
    state,
    pkce_verifier,
    provider: provider.to_owned(),
    nonce,
    exp: unix_now() + PENDING_MAX_AGE_SECS,
  }
}

/// Encrypted (private) cookie jar scoped to the OAuth routes.
fn pending_jar(cx: &Cx) -> impl Cookies + '_ {
  private_cookies(cx)
    .default_path("/api/auth")
    .default_http_only(true)
    .default_secure(true)
    .default_same_site(SameSite::Lax)
    .default_max_age(time::Duration::seconds(PENDING_MAX_AGE_SECS))
}

fn take_pending(cx: &Cx) -> Option<OAuthPending> {
  let store = cookie_store::<OAuthPending, _>(pending_jar(cx), PENDING_COOKIE);
  let pending = match store.parse() {
    Ok(Some(store)) => {
      let pending = store.get();
      store.remove();
      Some(pending)
    }
    Ok(None) => None,
    Err(_) => {
      cookie_store::<OAuthPending, _>(pending_jar(cx), PENDING_COOKIE).remove();
      None
    }
  };
  pending.filter(|p| p.exp >= unix_now())
}

async fn start(cx: &Cx, provider: Provider) -> Result<SeeOther> {
  let Some(config) = provider_config(cx, provider) else {
    return Ok(error_redirect("oauth_unavailable"));
  };
  let started = match provider {
    Provider::Google => google::start_google_async(&config)
      .await
      .map(|s| (s.authorize_url, s.pending)),
    Provider::Github => github::start_github_async(&config)
      .await
      .map(|s| (s.authorize_url, s.pending)),
  };
  let (authorize_url, pending) = match started {
    Ok(started) => started,
    Err(e) => {
      eprintln!("{} oauth start error: {e}", provider.slug());
      return Ok(error_redirect("oauth_unavailable"));
    }
  };
  if let Err(e) = cookie_store::<OAuthPending, _>(pending_jar(cx), PENDING_COOKIE)
    .set(pending)
    .commit()
  {
    eprintln!("could not store oauth state: {e}");
    return Ok(error_redirect("oauth_unavailable"));
  }
  Ok(see_other(authorize_url))
}

#[query_params]
pub struct CallbackQuery {
  code: Option<String>,
  state: Option<String>,
  error: Option<String>,
  error_description: Option<String>,
}

async fn callback(cx: &Cx, provider: Provider) -> Result<SeeOther> {
  // Always consume the state cookie, whatever happens next.
  let pending = take_pending(cx);
  let query = match query_params::<CallbackQuery>(cx) {
    Ok(query) => query,
    Err(_) => return Ok(error_redirect("invalid_callback")),
  };
  if let Some(error) = &query.error {
    let message = query.error_description.as_ref().unwrap_or(error);
    return Ok(error_redirect(message));
  }
  let Some(code) = query.code.as_deref().filter(|c| !c.is_empty()) else {
    return Ok(error_redirect("missing_code"));
  };
  let Some(returned_state) = query.state.as_deref().filter(|s| !s.is_empty()) else {
    return Ok(error_redirect("missing_state"));
  };
  let Some(pending) = pending else {
    return Ok(error_redirect("invalid_oauth_session"));
  };
  let Some(config) = provider_config(cx, provider) else {
    return Ok(error_redirect("oauth_unavailable"));
  };

  let profile = match provider {
    Provider::Google => google::finish_google(&config, &pending, code, returned_state).await,
    Provider::Github => github::finish_github(&config, &pending, code, returned_state).await,
  };
  let profile = match profile {
    Ok(profile) => profile,
    Err(e) => {
      eprintln!("{} oauth callback error: {e}", provider.slug());
      return Ok(error_redirect(&e));
    }
  };

  let state = context::<AppState>(cx);
  let user = match find_or_link_user(state, profile).await {
    Ok(user) => user,
    Err(LinkError::Banned) => return Ok(error_redirect("account_banned")),
    Err(LinkError::EmailRequired) => return Ok(error_redirect("email_required")),
    Err(LinkError::EmailConflict) => return Ok(error_redirect("email_conflict")),
    Err(LinkError::Db(e)) => {
      eprintln!("oauth account linking failed: {e}");
      return Ok(error_redirect("database_error"));
    }
  };
  if let Err(e) = sessions::create(cx, &state.db, &user.id).await {
    eprintln!("could not start session: {e}");
    return Ok(error_redirect("session_error"));
  }
  Ok(see_other("/"))
}

/// `GET /api/auth/google`: redirect to Google.
#[route(GET "/api/auth/google")]
pub async fn google_start(cx: &Cx) -> Result<SeeOther> {
  start(cx, Provider::Google).await
}

/// `GET /api/auth/callback/google`.
#[route(GET "/api/auth/callback/google")]
pub async fn google_callback(cx: &Cx) -> Result<SeeOther> {
  callback(cx, Provider::Google).await
}

/// `GET /api/auth/github`: redirect to GitHub.
#[route(GET "/api/auth/github")]
pub async fn github_start(cx: &Cx) -> Result<SeeOther> {
  start(cx, Provider::Github).await
}

/// `GET /api/auth/callback/github`.
#[route(GET "/api/auth/callback/github")]
pub async fn github_callback(cx: &Cx) -> Result<SeeOther> {
  callback(cx, Provider::Github).await
}
