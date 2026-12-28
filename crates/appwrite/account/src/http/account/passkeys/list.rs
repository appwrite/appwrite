//! `GET /v1/account/passkeys`: `Modules/Account/Http/Account/Passkeys/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Authenticator;
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::PasskeyListModel;
use appwrite_core::{ok, params};

use crate::ACCOUNT;

params! { Params {
    queries: param!("queries", QueryList(&collections::PASSKEYS, "Passkeys"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter and order on the following attributes: $id, $createdAt, $updatedAt, name, accessedAt"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/account/passkeys",
    name: "listPasskeys",
    sdk: "listPasskeys",
    scopes: ACCOUNT,
    summary: "List passkeys",
    description: "Get the list of verified passkeys registered by the currently logged in user.",
    group: "passkeys",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("passkeyList")],
    serve: Rust(action)
);

/// `GET /v1/account/passkeys`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let mut queries = params.queries;
    let db = context.db()?;
    // A project key has no user, so it owns no passkeys.
    let Some(user) = context.user() else {
        return Ok(context.ok(&PasskeyListModel { total: 0, passkeys: &[] }));
    };
    for filter in Authenticator::verified_passkeys(user) {
        queries.push(filter);
    }
    queries
        .resolve_cursor::<Authenticator>(&db, "authenticators", "Passkey", |cursor| cursor.is_passkey_of(user))
        .await?;
    let (passkeys, total) = queries.find_page::<Authenticator>(&db, "authenticators", params.total).await?;
    Ok(context.ok(&PasskeyListModel { total, passkeys: &passkeys }))
}
