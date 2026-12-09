//! `GET /v1/users/:userId/passkeys`: `Modules/Users/Http/Users/Passkeys/XList.php`.

use utopia_database::PermissionType;
use utopia_database::Query;
use utopia_database::query::ParsedQuery;
use utopia_http::Response;

use appwrite_core::database::documents::{self, Authenticator};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::PasskeyListModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::READ;
use crate::base;
use crate::http::users::passkeys::{PASSKEY, of_user};

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/passkeys",
    name: "listUserPasskeys",
    sdk: "listPasskeys",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/passkeys`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let mut queries = context.queries(&collections::PASSKEYS)?;
    let include_total = context.optional_bool("total", true)?;
    let user = base::user_or_404(context, &user_id).await?;
    queries.push(Query::equal("userInternalId", [user.sequence.to_string()]));
    queries.push(Query::equal("type", [PASSKEY]));
    queries.push(Query::equal("verified", [true]));
    let db = context.db()?;
    if let Some(id) = base::cursor_id(&queries)? {
        let cursor = db.get_document("authenticators", &id, Vec::new(), false).await?;
        if cursor.is_empty() || !of_user(&Authenticator::from(&cursor), &user) {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Passkey '{id}' for the 'cursor' value not found."),
            ));
        }
        base::set_cursor(&mut queries, cursor);
    }
    let ParsedQuery { filters, .. } = Query::group_by_type(&queries)?;
    let passkeys = db.find("authenticators", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("authenticators", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let passkeys: Vec<Authenticator> = documents::all(&passkeys);
    Ok(context.ok(&PasskeyListModel { total, passkeys: &passkeys }))
}
