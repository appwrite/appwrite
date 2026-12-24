//! What the key routes share. The collection also has the keys of organizations and accounts.
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::Database;
use utopia_database::datetime::Timestamp;

use crate::model::{Key, KeyRow};

pub(super) const COLLECTION: &str = "keys";

/// The key, if it is one of the request's project.
pub(super) async fn find(ctx: &ActionContext<'_>, db: &Database, id: &str) -> Result<KeyRow> {
    let key = KeyRow(db.authorization().skip(db.get_document(COLLECTION, id, Vec::new(), false)).await?);
    if !key.belongs_to(&ctx.project().sequence) {
        return Err(Error::new(ErrorType::KeyNotFound));
    }

    Ok(key)
}

/// A JWT stands in for its session for a few minutes, and a key it left behind would outlive it. A key
/// hands out no more than it holds.
pub(super) fn check_grant(ctx: &ActionContext<'_>, scopes: &[String], expire: Option<Timestamp>) -> Result<()> {
    let is_granted = ctx.api_key().is_none_or(|key| key.may_create_project_key(scopes, expire));
    if ctx.has_jwt_header() || !is_granted {
        return Err(Error::new(ErrorType::KeyCreationDenied));
    }

    Ok(())
}

/// Its secret is only for callers that could have created the key, never for a JWT.
pub(super) fn show(ctx: &ActionContext<'_>, key: &KeyRow) -> Key {
    let shows_secret = ctx.has_scope("keys.write")
        && !ctx.has_jwt_header()
        && ctx.api_key().is_none_or(|own| key.may_be_created_by(own));

    if shows_secret { Key::new(&key.0) } else { Key::without_secret(&key.0) }
}
