//! The verified passkeys of the account (authenticators of type `passkey`).

use utopia_database::{Document, PermissionType, Query, Value};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::documents::{self, Authenticator};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::Context;
use appwrite_core::response::{PasskeyListModel, PasskeyModel};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

/// `Ceremony::TYPE`.
const PASSKEY: &str = "passkey";

/// `$user->getSequence()`, of the caller (also while impersonating).
fn caller_sequence(context: &Context) -> String {
    context.user.as_ref().map(|user| user.sequence).unwrap_or_default().to_string()
}

/// Whether an authenticator is a passkey of the user with `sequence`.
fn owned(passkey: &Authenticator, sequence: &str) -> bool {
    passkey.kind.as_deref() == Some(PASSKEY) && passkey.user_internal_id == sequence
}

/// `GET /v1/account/passkeys`.
pub async fn list(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::PASSKEYS)?;
    let include_total = context.optional_bool("total", true)?;
    let sequence = caller_sequence(context);
    queries.push(Query::equal("userInternalId", [sequence.as_str()]));
    queries.push(Query::equal("type", [PASSKEY]));
    queries.push(Query::equal("verified", [true]));

    let db = context.db()?;
    if let Some(id) = cursor_id(&queries)? {
        let cursor = db.get_document("authenticators", &id, Vec::new(), false).await?;
        if cursor.is_empty() || !owned(&Authenticator::from(&cursor), &sequence) {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Passkey '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let passkeys = db.find("authenticators", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("authenticators", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let passkeys: Vec<Authenticator> = documents::all(&passkeys);
    Ok(context.ok(&PasskeyListModel { total, passkeys: &passkeys }))
}

/// `GET /v1/account/passkeys/:passkeyId`.
pub async fn get(context: &mut Context) -> Result<Response> {
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let sequence = caller_sequence(context);
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", &passkey_id).await? {
        Some(passkey) if owned(&passkey, &sequence) && passkey.verified == Some(true) => {
            Ok(context.ok(&PasskeyModel { passkey: &passkey }))
        }
        _ => Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
}

/// The caller's id, for the purge of its cached document.
fn caller_id(context: &Context) -> String {
    context.user.as_ref().map(|user| user.id.clone()).unwrap_or_default()
}

/// `PATCH /v1/account/passkeys/:passkeyId`: renames a verified passkey.
pub async fn update(context: &mut Context) -> Result<Response> {
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let name = context.required_str("name", &Text::new(128))?;
    let (sequence, user_id) = (caller_sequence(context), caller_id(context));
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", &passkey_id).await? {
        Some(passkey) if owned(&passkey, &sequence) && passkey.verified == Some(true) => {}
        _ => return Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
    let mut updates = Document::default();
    updates.put("name", Value::from(name.as_str()));
    let updated = db.update_document("authenticators", &passkey_id, updates).await?;
    db.purge_cached_document("users", &user_id).await?;
    Ok(context.ok(&PasskeyModel { passkey: &Authenticator::from(&updated) }))
}

/// `DELETE /v1/account/passkeys/:passkeyId`: a passkey of the caller's,
/// verified or not. The route needs a recent sign-in (`recentSession`).
pub async fn delete(context: &mut Context) -> Result<Response> {
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let (sequence, user_id) = (caller_sequence(context), caller_id(context));
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", &passkey_id).await? {
        Some(passkey) if owned(&passkey, &sequence) => {}
        _ => return Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
    db.delete_document("authenticators", &passkey_id).await?;
    db.purge_cached_document("users", &user_id).await?;
    Ok(context.no_content())
}
