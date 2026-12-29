//! `GET /v1/account/identities`: `Modules/Account/Http/Account/Identities/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Identity;
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::IdentityListModel;
use appwrite_core::{ok, params};

use crate::ACCOUNT;

params! { Params {
    queries: param!("queries", QueryList(&collections::IDENTITIES, "Identities"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: userId, provider, providerUid, providerEmail, providerAccessTokenExpiry"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/account/identities",
    name: "listIdentities",
    sdk: "listIdentities",
    scopes: ACCOUNT,
    summary: "List identities",
    description: "/docs/references/account/list-identities.md",
    group: "identities",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("identityList")],
    serve: Rust(action)
);

/// `GET /v1/account/identities`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let mut queries = params.queries;
    let db = context.db()?;
    // A project key has no user, so it owns no identities.
    let Some(user) = context.roles_user() else {
        return Ok(context.ok(&IdentityListModel { total: 0, identities: &[], render: context.render() }));
    };
    queries.push(Identity::for_user(user));
    queries.resolve_cursor::<Identity>(&db, "identities", "Identity", |_| true).await?;
    let (identities, total) = queries.find_page::<Identity>(&db, "identities", params.total).await?;
    Ok(context.ok(&IdentityListModel { total, identities: &identities, render: context.render() }))
}
