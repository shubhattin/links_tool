//! Short links: listing and validated writes for the admin UI.
//!
//! A link is `id` (the public path segment), an optional `name` label, the
//! target `link` (may contain `{0}`, filled from `/{id}/{num}`), the
//! `prefix_zeros` padding for that number, and `enabled`.
//!
//! Write functions return `Err(message)` for problems the user can fix (shown
//! in the form and a toast); database failures are logged and reported
//! generically.

use sea_orm::{ActiveModelTrait, DbErr, EntityTrait, QueryOrder, Set};

use crate::entities::links;
use crate::state::AppState;
use crate::utils::slug::validate_id;

pub type Link = links::Model;

pub const NAME_MAX_CHARS: usize = 30;
/// Upper bound for `prefix_zeros` (the padded number never needs more).
pub const PREFIX_ZEROS_MAX: i32 = 20;

/// The editable fields of a link, as typed into the form.
#[derive(Debug, Clone, Default)]
pub struct LinkInput {
  pub name: String,
  pub link: String,
  pub prefix_zeros: String,
  pub enabled: bool,
}

/// Validated, normalized [`LinkInput`].
#[derive(Debug, PartialEq, Eq)]
struct LinkFields {
  name: Option<String>,
  link: String,
  prefix_zeros: i32,
  enabled: bool,
}

fn db_error(e: &DbErr) -> String {
  eprintln!("database error: {e}");
  "Database error, try again".to_owned()
}

fn is_unique_violation(e: &DbErr) -> bool {
  matches!(
    e.sql_err(),
    Some(sea_orm::SqlErr::UniqueConstraintViolation(_))
  )
}

impl LinkInput {
  fn validate(&self) -> Result<LinkFields, String> {
    let link = self.link.trim();
    if link.is_empty() {
      return Err("Link URL is required".to_owned());
    }
    let name = self.name.trim();
    if name.chars().count() > NAME_MAX_CHARS {
      return Err(format!("Name must be at most {NAME_MAX_CHARS} characters"));
    }
    let prefix = self.prefix_zeros.trim();
    let prefix_zeros = if prefix.is_empty() {
      0
    } else {
      match prefix.parse::<i32>() {
        Ok(n) if (0..=PREFIX_ZEROS_MAX).contains(&n) => n,
        _ => {
          return Err(format!(
            "Prefix zeros must be a whole number from 0 to {PREFIX_ZEROS_MAX}"
          ));
        }
      }
    };
    Ok(LinkFields {
      name: (!name.is_empty()).then(|| name.to_owned()),
      link: link.to_owned(),
      prefix_zeros,
      enabled: self.enabled,
    })
  }
}

/// Every link, ordered by id.
pub async fn list(state: &AppState) -> Result<Vec<Link>, DbErr> {
  links::Entity::find()
    .order_by_asc(links::Column::Id)
    .all(&state.db)
    .await
}

/// Create a link. Returns its id.
pub async fn create(state: &AppState, id: &str, input: &LinkInput) -> Result<String, String> {
  let id = id.trim();
  validate_id(id)?;
  let fields = input.validate()?;
  let model = links::ActiveModel {
    id: Set(id.to_owned()),
    enabled: Set(fields.enabled),
    link: Set(fields.link),
    prefix_zeros: Set(fields.prefix_zeros),
    name: Set(fields.name),
  };
  match model.insert(&state.db).await {
    Ok(row) => Ok(row.id),
    Err(e) if is_unique_violation(&e) => Err(format!("Link ID '{id}' already exists")),
    Err(e) => Err(db_error(&e)),
  }
}

/// Update everything except the id. Returns the id.
pub async fn update(state: &AppState, id: &str, input: &LinkInput) -> Result<String, String> {
  let fields = input.validate()?;
  let row = links::Entity::find_by_id(id)
    .one(&state.db)
    .await
    .map_err(|e| db_error(&e))?
    .ok_or_else(|| "Link not found (it may have been deleted)".to_owned())?;
  let mut model: links::ActiveModel = row.into();
  model.enabled = Set(fields.enabled);
  model.link = Set(fields.link);
  model.prefix_zeros = Set(fields.prefix_zeros);
  model.name = Set(fields.name);
  model
    .update(&state.db)
    .await
    .map(|row| row.id)
    .map_err(|e| db_error(&e))
}

/// Delete a link. Returns its id.
pub async fn delete(state: &AppState, id: &str) -> Result<String, String> {
  let result = links::Entity::delete_by_id(id)
    .exec(&state.db)
    .await
    .map_err(|e| db_error(&e))?;
  if result.rows_affected == 0 {
    return Err("Link not found (it may have been deleted)".to_owned());
  }
  Ok(id.to_owned())
}

#[cfg(test)]
mod tests {
  use super::*;

  fn input(name: &str, link: &str, prefix: &str) -> LinkInput {
    LinkInput {
      name: name.to_owned(),
      link: link.to_owned(),
      prefix_zeros: prefix.to_owned(),
      enabled: true,
    }
  }

  #[test]
  fn normalizes_fields() {
    assert_eq!(
      input("  ", " https://x.org/{0} ", "").validate().unwrap(),
      LinkFields {
        name: None,
        link: "https://x.org/{0}".to_owned(),
        prefix_zeros: 0,
        enabled: true,
      }
    );
    let fields = input(" Gita ", "https://x.org", " 3 ").validate().unwrap();
    assert_eq!(fields.name.as_deref(), Some("Gita"));
    assert_eq!(fields.prefix_zeros, 3);
  }

  #[test]
  fn rejects_bad_fields() {
    assert!(input("", " ", "0").validate().is_err());
    assert!(
      input(&"n".repeat(31), "https://x.org", "0")
        .validate()
        .is_err()
    );
    for bad in ["-1", "1.5", "x", "21"] {
      assert!(
        input("", "https://x.org", bad).validate().is_err(),
        "{bad} should be rejected"
      );
    }
  }
}
