//! Set (or create) an email/password login. Public sign-up is disabled, so
//! this is how a password account gets created or reset.
//!
//! ```bash
//! # password from $LINKS_TOOL_PASSWORD, or typed at the prompt
//! cargo run --example set_password -- admin@example.org
//! cargo run --example set_password -- admin@example.org --admin --name "Site Admin"
//! cargo run --example set_password -- admin@example.org --prod
//! ```
//!
//! An existing user keeps its role unless `--admin` is given. A new user is
//! created with role `user` (or `admin` with `--admin`).

#[path = "inc/cli_log.rs"]
mod cli_log;

use chrono::Utc;
use links_tool::entities::{account, user};
use links_tool::features::auth::{
  ADMIN_ROLE, CREDENTIAL_PROVIDER, DEFAULT_USER_ROLE, password::hash_password,
};
use links_tool::utils::db::connect;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set, TransactionTrait};
use std::io::BufRead;

struct Args {
  email: String,
  name: Option<String>,
  admin: bool,
  prod: bool,
}

fn parse_args() -> Result<Args, String> {
  let mut email = None;
  let mut name = None;
  let mut admin = false;
  let mut prod = false;
  let mut args = std::env::args().skip(1);
  while let Some(arg) = args.next() {
    match arg.as_str() {
      "--admin" => admin = true,
      "--prod" => prod = true,
      "--dev" => prod = false,
      "--name" => name = Some(args.next().ok_or("--name needs a value")?),
      other if other.starts_with("--") => return Err(format!("unknown flag `{other}`")),
      other => email = Some(other.trim().to_lowercase()),
    }
  }
  let email = email
    .filter(|e| e.contains('@'))
    .ok_or("usage: set_password <email> [--admin] [--name NAME] [--prod]".to_owned())?;
  Ok(Args {
    email,
    name,
    admin,
    prod,
  })
}

fn read_password() -> Result<String, Box<dyn std::error::Error>> {
  if let Ok(password) = std::env::var("LINKS_TOOL_PASSWORD") {
    return Ok(password);
  }
  cli_log::prompt_line("Password (8-128 chars, echoed): ");
  std::io::Write::flush(&mut std::io::stdout())?;
  let mut line = String::new();
  std::io::stdin().lock().read_line(&mut line)?;
  Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
  let _ = dotenvy::dotenv();
  let _ = dotenvy::from_filename(".env.local");
  let args = parse_args()?;
  let url_var = if args.prod {
    "PG_DATABASE_URL1"
  } else {
    "PG_DATABASE_URL"
  };
  let url = std::env::var(url_var).map_err(|_| format!("{url_var} must be set"))?;

  let password = read_password()?;
  if !(8..=128).contains(&password.len()) {
    return Err("password must be 8-128 characters".into());
  }
  let hash = hash_password(&password).map_err(|e| e.to_string())?;

  let db = connect(&url).await?;
  let txn = db.begin().await?;
  let now = Utc::now().fixed_offset();

  let existing = user::Entity::find()
    .filter(user::Column::Email.eq(&args.email))
    .one(&txn)
    .await?;
  let user_id = match existing {
    Some(row) => {
      let id = row.id.clone();
      let mut model: user::ActiveModel = row.into();
      if args.admin {
        model.role = Set(ADMIN_ROLE.to_owned());
      }
      if let Some(name) = &args.name {
        model.name = Set(name.clone());
      }
      model.updated_at = Set(now);
      model.update(&txn).await?;
      id
    }
    None => {
      let id = uuid::Uuid::new_v4().to_string();
      user::ActiveModel {
        id: Set(id.clone()),
        name: Set(args.name.clone().unwrap_or_else(|| args.email.clone())),
        email: Set(args.email.clone()),
        email_verified: Set(false),
        image: Set(None),
        role: Set(
          if args.admin {
            ADMIN_ROLE
          } else {
            DEFAULT_USER_ROLE
          }
          .to_owned(),
        ),
        banned: Set(false),
        ban_reason: Set(None),
        ban_expires: Set(None),
        username: Set(None),
        display_username: Set(None),
        is_maintainer: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
      }
      .insert(&txn)
      .await?;
      id
    }
  };

  let credential = account::Entity::find()
    .filter(account::Column::UserId.eq(user_id.clone()))
    .filter(account::Column::ProviderId.eq(CREDENTIAL_PROVIDER))
    .one(&txn)
    .await?;
  match credential {
    Some(row) => {
      let mut model: account::ActiveModel = row.into();
      model.password = Set(Some(hash));
      model.updated_at = Set(now);
      model.update(&txn).await?;
    }
    None => {
      account::ActiveModel {
        id: Set(uuid::Uuid::new_v4().to_string()),
        account_id: Set(args.email.clone()),
        provider_id: Set(CREDENTIAL_PROVIDER.to_owned()),
        user_id: Set(user_id),
        password: Set(Some(hash)),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
      }
      .insert(&txn)
      .await?;
    }
  }
  txn.commit().await?;
  cli_log::ok(&format!("password set for {}", args.email));
  Ok(())
}
