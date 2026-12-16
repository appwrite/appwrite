//! `GET /v1/teams/:teamId/memberships`: `Modules/Teams/Http/Memberships/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::documents::{self, Membership};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::{MembershipListModel, MembershipModel};
use appwrite_core::validators::uid;

use super::{Privacy, Shown, members, names_user};
use crate::READ;
use crate::http::teams::get::team_or_404;

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId/memberships",
    name: "listTeamMemberships",
    sdk: "listMemberships",
    scopes: READ,
    action: action
);

/// `GET /v1/teams/:teamId/memberships`: `total` counts the memberships the
/// queries match, while the list leaves out those that name no user.
pub async fn action(context: &mut Context) -> Result<Response> {
    let team_id = context.required_str("teamId", &uid())?;
    let mut queries = context.queries(&collections::MEMBERSHIPS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;
    let team = team_or_404(context, &team_id).await?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    queries.push(Query::equal("teamInternalId", [team.sequence.to_string()]));
    let db = context.db()?;
    resolve_cursor(&db, "memberships", &mut queries, "Membership").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let memberships: Vec<Membership> = documents::all(&db.find("memberships", queries, PermissionType::Read).await?);
    let total = if include_total { db.count("memberships", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let memberships: Vec<Membership> = memberships.into_iter().filter(names_user).collect();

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
