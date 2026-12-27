//! `GET /v1/teams/:teamId/memberships`: `Modules/Teams/Http/Memberships/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::documents::Membership;
use appwrite_core::platform::params::{Bool, Queries, QueryList, Text, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{MembershipListModel, MembershipModel};
use appwrite_core::{ok, params};

use super::{Privacy, Shown, members};
use crate::READ;
use crate::http::teams::get::team_or_404;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    queries: param!("queries", QueryList(&collections::MEMBERSHIPS, "Memberships"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: userId, teamId, invited, joined, confirm, roles"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId/memberships",
    name: "listTeamMemberships",
    sdk: "listMemberships",
    scopes: READ,
    summary: "List team memberships",
    description: "Use this endpoint to list a team's members using the team's ID. All team members have read access to this endpoint. Hide sensitive attributes from the response by toggling membership privacy in the Console.",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("membershipList")],
    serve: Rust(action)
);

/// `GET /v1/teams/:teamId/memberships`: `total` counts the memberships the
/// queries match, while the list leaves out those that name no user.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    list_memberships(context, &params.team_id, params.queries, &params.search, params.total).await
}

/// Apply the same team visibility, pagination and member privacy rules to every list.
pub async fn list_memberships(
    context: &mut ActionContext<'_>,
    team_id: &str,
    mut queries: Queries,
    search: &str,
    include_total: bool,
) -> Result<Response> {
    let team = team_or_404(context, team_id).await?;
    queries.search(search);
    queries.push(Membership::for_team(&team));
    let db = context.db()?;
    queries.resolve_cursor::<Membership>(&db, "memberships", "Membership", |_| true).await?;
    let (memberships, total) = context.search_page::<Membership>(&db, "memberships", queries, include_total).await?;
    let memberships: Vec<Membership> = memberships.into_iter().filter(Membership::names_user).collect();

    let privacy = Privacy::of(context);
    let privacies: Vec<Privacy> =
        memberships.iter().map(|membership| privacy.for_membership(context, membership)).collect();
    let read: Vec<&str> = memberships
        .iter()
        .zip(&privacies)
        .filter(|(_, privacy)| privacy.any())
        .map(|(membership, _)| membership.user_id.as_str())
        .collect();
    let members = members(&db, &read).await?;
    let shown: Vec<Shown> = memberships
        .iter()
        .zip(&privacies)
        .map(|(membership, privacy)| {
            let member = if privacy.any() { members.get(&membership.user_id) } else { None };
            Shown::of(member, *privacy)
        })
        .collect();

    let team_name = team.name.clone().unwrap_or_default();
    let render = context.render();
    let memberships: Vec<MembershipModel<'_>> =
        memberships.iter().zip(&shown).map(|(membership, shown)| shown.model(membership, &team_name, render)).collect();
    Ok(context.ok(&MembershipListModel { total, memberships }))
}
