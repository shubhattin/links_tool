//! Module-routed pages. `module_router!()` maps this module to `/`:
//!
//! - `/`: links admin ([`home`])
//! - `/{name}` and `/{name}/{num}`: public short-link redirects ([`slug`])
//!
//! Form routes (`/api/auth/*`, `/api/theme`) and procedures live in
//! [`crate::features`] / [`crate::views`] and are registered by `.discover()`.

pub mod slug;

use std::path::PathBuf;
use std::sync::Arc;

use topcoat::{
  Result,
  asset::{AssetBundle, RouterBuilderAssetExt},
  context::Cx,
  cookie::CookieLayer,
  router::{
    Body, LayerFn, LayerFuture, Next, Path, Router, RouterBuilderDiscoverExt, Slot,
    error::NotFoundError, layout, module_router, page, query_params, request::original_uri,
    response::Response,
  },
  runtime::{Event, RuntimeLayer, signal},
  session::SessionLifetime,
  tailwind,
  view::{View, view},
};

use crate::components::app_header::app_header;
use crate::components::auth_screens::{no_access, sign_in_card};
use crate::components::toast::{Toast, toaster};
use crate::features::auth::{Gate, email_prefill, error_message, gate, sessions::SESSION_LIFETIME};
use crate::features::theme::theme;
use crate::state::AppState;
use crate::utils::config::EnvConfig;
use crate::views::links::links_section;

/// Where the Topcoat asset bundle (CSS, runtime script) lives at runtime.
pub enum AssetSource {
  /// `assets/` next to the executable (`topcoat dev`, `topcoat asset bundle`).
  NextToExecutable,
  /// A bundle directory, resolved against the executable's directory first and
  /// then the working directory (Vercel ships it via `includeFiles`).
  Directory(&'static str),
}

impl AssetSource {
  fn load(self) -> AssetBundle {
    match self {
      Self::NextToExecutable => AssetBundle::load().expect("asset bundle next to the executable"),
      Self::Directory(dir) => {
        let exe_dir = std::env::current_exe()
          .ok()
          .and_then(|p| p.parent().map(|p| p.join(dir)));
        for candidate in exe_dir.into_iter().chain([PathBuf::from(dir)]) {
          if candidate.join("manifest.toml").is_file() {
            return AssetBundle::load_dir(&candidate).expect("load asset bundle");
          }
        }
        panic!("asset bundle `{dir}` not found (run build.sh / topcoat asset bundle)");
      }
    }
  }
}

/// Load env, validate config and connect to Postgres.
pub async fn init_state() -> std::result::Result<AppState, String> {
  let _ = dotenvy::dotenv();
  let _ = dotenvy::from_filename(".env.local");

  let config = EnvConfig::from_env()?;
  let database_url = std::env::var("PG_DATABASE_URL")
    .map_err(|_| "PG_DATABASE_URL must be set: missing environment variable".to_owned())?;
  let db = crate::utils::db::connect(&database_url)
    .await
    .map_err(|e| format!("failed to connect to database: {e}"))?;

  Ok(AppState {
    db,
    config: Arc::new(config),
  })
}

/// The application router.
pub fn router(state: AppState, assets: AssetSource) -> Router {
  let cookie_key = state.config.cookie_key.clone();
  module_router!()
    .discover()
    .with(state)
    .with(cookie_key)
    .with(SessionLifetime(SESSION_LIFETIME))
    .assets(assets.load())
    .layer(LayerFn::new(None::<&Path>, not_found))
    .layer(CookieLayer::new())
    // Register the runtime after the application layers so reruns use them too.
    .layer(RuntimeLayer::new())
    .build()
}

/// Unmatched paths (e.g. `/a/b/c`) get the same plain-text 404 the axum
/// fallback returned. Pathless (registered with `LayerFn::new(None, ..)`), so
/// it also wraps routing misses, which arrive as a `NotFoundError`.
fn not_found<'a>(cx: &'a Cx, body: Body, next: Next<'a>) -> LayerFuture<'a> {
  Box::pin(async move {
    match next.run(cx, body).await {
      Err(e) if e.is::<NotFoundError>() => Ok(not_found_response(original_uri(cx).path())),
      other => other,
    }
  })
}

fn not_found_response(path: &str) -> Response {
  let mut response = Response::new(Body::from(format!("Not found: {path}")));
  *response.status_mut() = http::StatusCode::NOT_FOUND;
  response.headers_mut().insert(
    http::header::CONTENT_TYPE,
    http::HeaderValue::from_static("text/plain; charset=utf-8"),
  );
  response
}

#[layout]
async fn root(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
  let theme = theme(cx);
  Ok(view! {
    <!DOCTYPE html>
    <html lang="en" class=(theme.html_class()) style=(theme.color_scheme())>
        <head>
            <meta charset="utf-8">
            <meta name="viewport" content="width=device-width, initial-scale=1">
            <meta name="robots" content="noindex">
            <title>"Links Tool"</title>
            <link rel="icon" href="/favicon.ico">
            <link rel="stylesheet" href=(tailwind::stylesheet!())>
            topcoat::runtime::script()
            topcoat::dev::script()
        </head>
        <body
            @keydown=$(|e: Event| {
                // `/` focuses the page's search box (unless already typing).
                if e.key == "/" {
                    if !e.ctrl_key {
                        if !e.meta_key {
                            if !e.alt_key {
                                // `${e}` wraps the DOM event in `.inner`.
                                let _js = raw!(
                                    "(() => { const ev = ${e}.inner; if (ev.target?.closest?.('input, textarea, select, [contenteditable=\"true\"], dialog[open]')) return; const s = document.querySelector('[data-search]'); if (s) { ev.preventDefault(); s.focus(); } })()",
                                    (),
                                );
                            }
                        }
                    }
                }
            })
        >
            (slot)
        </body>
    </html>
})
}

#[query_params]
pub struct HomeQuery {
  /// Sign-in error code from `/api/auth/*` redirects.
  error: Option<String>,
}

#[page]
pub async fn home(cx: &Cx) -> Result<impl View> {
  let gate = gate(cx).await?;
  let error = match query_params::<HomeQuery>(cx) {
    Ok(q) => q.error.as_deref().map(error_message),
    Err(_) => None,
  };
  let email = email_prefill(cx);
  let toast = signal(cx, Toast::default);
  let user = match gate {
    Gate::SignedOut => None,
    Gate::NoAccess(u) | Gate::Admin(u) => Some(u),
  };

  Ok(view! {
    <div class="flex min-h-svh flex-col bg-background text-foreground">
        app_header(user: user)
        <main class="mx-auto w-full max-w-5xl flex-1 px-4 py-8">
            match gate {
                Gate::SignedOut => {
                    sign_in_card(error: error.as_deref(), email: &email)
                }
                Gate::NoAccess(user) => {
                    no_access(user: user)
                }
                Gate::Admin(_) => {
                    links_section(toast: &toast)
                }
            }
        </main>
    </div>
    toaster(toast: &toast)
})
}
