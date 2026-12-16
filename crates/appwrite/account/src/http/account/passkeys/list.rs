//! `GET /v1/account/passkeys`: `Modules/Account/Http/Account/Passkeys/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::documents::{self, Authenticator};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::PasskeyListModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::ACCOUNT;
use crate::http::account::passkeys::{PASSKEY, caller_sequence, owned};

pub const ROUTE: Route = route!(
    GET "/v1/account/passkeys",
    name: "listPasskeys",
    sdk: "listPasskeys",
    scopes: ACCOUNT,
    action: action
);

/// `GET /v1/account/passkeys`.
pub async fn action(context: &mut Context) -> Result<Response> {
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
