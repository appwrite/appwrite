//! `GET /v1/users/:userId/passkeys`: `Modules/Users/Http/Users/Passkeys/XList.php`.

use crate::READ;
use crate::base;
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Authenticator;
use appwrite_core::platform::params::{Bool, QueryList, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::PasskeyListModel;
use appwrite_core::{ok, params};
use utopia_http::Response;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    queries: param!("queries", QueryList(&collections::PASSKEYS, "Passkeys"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter and order on the following attributes: $id, $createdAt, $updatedAt, name, accessedAt"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/passkeys",
    name: "listUserPasskeys",
    sdk: "listPasskeys",
    scopes: READ,
    summary: "List user passkeys",
    description: "Get the list of verified passkeys registered by a user.",
    group: "passkeys",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("passkeyList")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/passkeys`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let mut queries = params.queries;
    for filter in Authenticator::verified_passkeys(&user) {
        queries.push(filter);
    }
    queries
        .resolve_cursor::<Authenticator>(&db, "authenticators", "Passkey", |cursor| cursor.is_passkey_of(&user))
        .await?;
    let (passkeys, total) = queries.find_page::<Authenticator>(&db, "authenticators", params.total).await?;
    Ok(context.ok(&PasskeyListModel { total, passkeys: &passkeys }))
}
