//! The verified passkeys of the account (authenticators of type `passkey`).

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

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
