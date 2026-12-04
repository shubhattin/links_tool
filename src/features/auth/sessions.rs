//! Session records in the `session` table.
//!
//! Topcoat's session module owns the token and its cookie (`__Host-session`,
//! `Secure`, `HttpOnly`, `SameSite=Lax`). We store the token's SHA-256 hash
//! (hex) with the user id and expiry, and look it up on each request.

use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, FixedOffset, Utc};
use sea_orm::{ActiveModelTrait, ColumnTrait, DbErr, EntityTrait, QueryFilter, Set};
use topcoat::{
  Result,
  context::Cx,
  router::error::internal_server_error,
  session::{self, TokenHash},
};

use crate::entities::{session as session_row, user};
use crate::utils::db::DbPool;

/// Session lifetime (cookie `Max-Age` and record expiry); slides on use.
pub const SESSION_LIFETIME: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Re-issue the cookie at most this often (sliding expiry granularity).
const REFRESH_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
/// Minimum interval between expired-session purges per process.
const PURGE_MIN_INTERVAL: Duration = Duration::from_secs(5 * 60 * 60);

static LAST_PURGE: Mutex<Option<Instant>> = Mutex::new(None);

fn hash_hex(hash: &TokenHash) -> String {
  hex::encode(**hash)
}

fn timestamp(at: SystemTime) -> DateTime<FixedOffset> {
  DateTime::<Utc>::from(at).fixed_offset()
}

fn now() -> DateTime<FixedOffset> {
  Utc::now().fixed_offset()
}

/// Start a session for `user_id`: issue the cookie and record its hash.
pub async fn create(cx: &Cx, db: &DbPool, user_id: &str) -> Result<()> {
  maybe_purge_expired(db).await;
  let issued = session::start(cx).await?;
  let at = now();
  session_row::ActiveModel {
    id: Set(uuid::Uuid::new_v4().to_string()),
    user_id: Set(user_id.to_owned()),
    token_hash: Set(hash_hex(&issued.token_hash)),
    expires_at: Set(timestamp(issued.expires_at)),
    created_at: Set(at),
    updated_at: Set(at),
  }
  .insert(db)
  .await
  .map_err(internal_server_error)?;
  Ok(())
}

/// The unexpired session record for a token hash, with its user.
pub async fn find(
  db: &DbPool,
  hash: &TokenHash,
) -> std::result::Result<Option<(session_row::Model, user::Model)>, DbErr> {
  let found = session_row::Entity::find()
    .filter(session_row::Column::TokenHash.eq(hash_hex(hash)))
    .find_also_related(user::Entity)
    .one(db)
    .await?;
  Ok(match found {
    Some((row, Some(user))) if row.expires_at > now() => Some((row, user)),
    _ => None,
  })
}

/// Sliding expiry: once a day, re-issue the cookie with a full lifetime and
/// extend the record. Must run before the response starts (it sets a cookie).
pub async fn refresh_if_due(cx: &Cx, db: &DbPool, row: &session_row::Model) -> Result<()> {
  let remaining = (row.expires_at - now()).to_std().unwrap_or_default();
  if remaining + REFRESH_AFTER > SESSION_LIFETIME {
    return Ok(());
  }
  if let Some(issued) = session::refresh(cx).await? {
    let mut model: session_row::ActiveModel = row.clone().into();
    model.expires_at = Set(timestamp(issued.expires_at));
    model.updated_at = Set(now());
    model.update(db).await.map_err(internal_server_error)?;
  }
  Ok(())
}

/// End the current session: clear the cookie and delete its record.
pub async fn stop(cx: &Cx, db: &DbPool) -> Result<()> {
  if let Some(hash) = session::stop(cx).await? {
    session_row::Entity::delete_many()
      .filter(session_row::Column::TokenHash.eq(hash_hex(&hash)))
      .exec(db)
      .await
      .map_err(internal_server_error)?;
  }
  Ok(())
}

/// Delete expired records, at most once per [`PURGE_MIN_INTERVAL`] per process.
async fn maybe_purge_expired(db: &DbPool) {
  {
    let mut last = LAST_PURGE
      .lock()
      .unwrap_or_else(std::sync::PoisonError::into_inner);
    if last.is_some_and(|at| at.elapsed() < PURGE_MIN_INTERVAL) {
      return;
    }
    *last = Some(Instant::now());
  }
  if let Err(e) = session_row::Entity::delete_many()
    .filter(session_row::Column::ExpiresAt.lt(now()))
    .exec(db)
    .await
  {
    eprintln!("purging expired sessions failed: {e}");
  }
}
