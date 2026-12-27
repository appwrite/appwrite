//! `GET /v1/users/identities`: `Modules/Users/Http/Users/Identities/XList.php`.

use crate::READ;
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Identity;
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::IdentityListModel;
use appwrite_core::{ok, params};
use utopia_http::Response;

params! { Params {
    queries: param!("queries", QueryList(&collections::IDENTITIES, "Identities"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: userId, provider, providerUid, providerEmail, providerAccessTokenExpiry"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/identities",
    name: "listIdentities",
    sdk: "listIdentities",
    scopes: READ,
    summary: "List identities",
    description: "Get identities for all users.",
    group: "identities",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("identityList")],
    serve: Rust(action)
);

/// `GET /v1/users/identities`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let mut queries = params.queries;
    queries.search(&params.search);
    queries.resolve_cursor::<Identity>(&db, "identities", "User", |_| true).await?;
    let (identities, total) = queries.find_page::<Identity>(&db, "identities", params.total).await?;
    Ok(context.ok(&IdentityListModel { total, identities: &identities, render: context.render() }))
}
