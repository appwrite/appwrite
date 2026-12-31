//! `GET /v1/users/:userId/memberships`: `Modules/Users/Http/Users/Memberships/XList.php`.

use crate::READ;
use crate::base;
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Membership;
use appwrite_core::database::memberships::team_names;
use appwrite_core::platform::params::{Bool, QueryList, Text, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{MembershipListModel, MembershipModel};
use appwrite_core::{ok, params};
use utopia_http::Response;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    queries: param!("queries", QueryList(&collections::MEMBERSHIPS, "Memberships"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: userId, teamId, invited, joined, confirm, roles"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/memberships",
    name: "listUserMemberships",
    sdk: "listMemberships",
    scopes: READ,
    summary: "List user memberships",
    description: "Get the user membership list by its unique ID.",
    group: "memberships",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("membershipList")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/memberships`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let mut queries = params.queries;
    queries.search(&params.search);
    queries.push(Membership::for_user(&user));
    queries.resolve_cursor::<Membership>(&db, "memberships", "Membership", |_| true).await?;
    let (memberships, total) = context.search_page::<Membership>(&db, "memberships", queries, params.total).await?;

    let team_ids: Vec<&str> = memberships.iter().map(|m| m.team_id.as_str()).collect();
    let team_names = team_names(&db, &team_ids).await?;
    let user_name = user.name.clone().unwrap_or_default();
    let user_email = user.email.clone().unwrap_or_default();
    let render = context.render();
    let models: Vec<MembershipModel<'_>> = memberships
        .iter()
        .zip(team_names.iter())
        .map(|(m, team_name)| MembershipModel::new(m, &user_name, &user_email, team_name, render))
        .collect();
    Ok(context.ok(&MembershipListModel { total, memberships: models }))
}
