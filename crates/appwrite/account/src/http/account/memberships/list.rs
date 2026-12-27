//! `GET /v1/account/memberships`: `Modules/Account/Http/Account/Memberships/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::{Membership, User};
use appwrite_core::database::memberships::team_names;
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{MembershipListModel, MembershipModel};
use appwrite_core::{ok, params};

use crate::ACCOUNT;

params! { Params {
    queries: param!("queries", QueryList(&collections::MEMBERSHIPS, "Memberships"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: userId, teamId, invited, joined, confirm, roles"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/account/memberships",
    name: "listMemberships",
    sdk: "listMemberships",
    scopes: ACCOUNT,
    summary: "List account memberships",
    description: "Get the team memberships of the currently logged in user.",
    group: "teams",
    auth: &["Session", "JWT"],
    params: Params,
    responses: &[ok!("membershipList")],
    serve: Rust(action)
);

/// `GET /v1/account/memberships`: the caller's own, also while impersonating.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let mut queries = params.queries;
    let db = context.db()?;
    let fallback = User::default();
    let user = context.user().unwrap_or(&fallback);
    queries.push(Membership::for_user(user));
    queries.resolve_cursor::<Membership>(&db, "memberships", "Membership", |cursor| cursor.is_member(user)).await?;
    let (memberships, total) = queries.find_page::<Membership>(&db, "memberships", params.total).await?;
    let team_ids: Vec<&str> = memberships.iter().map(|membership| membership.team_id.as_str()).collect();
    let team_names = team_names(&db, &team_ids).await?;
    let user_name = user.name.as_deref().unwrap_or_default();
    let user_email = user.email.as_deref().unwrap_or_default();
    let render = context.render();
    let memberships: Vec<MembershipModel<'_>> = memberships
        .iter()
        .zip(&team_names)
        .map(|(membership, team_name)| MembershipModel::new(membership, user_name, user_email, team_name, render))
        .collect();
    Ok(context.ok(&MembershipListModel { total, memberships }))
}
