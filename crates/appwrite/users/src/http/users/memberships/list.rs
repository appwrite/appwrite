//! `GET /v1/users/:userId/memberships`: `Modules/Users/Http/Users/Memberships/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Membership};
use appwrite_core::database::memberships::team_names;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::{MembershipListModel, MembershipModel};
use appwrite_core::validators::uid;

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/memberships",
    name: "listUserMemberships",
    sdk: "listMemberships",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/memberships`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let mut queries = context.queries(&collections::MEMBERSHIPS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;
    let user = base::user_or_404(context, &user_id).await?;
    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    queries.push(Query::equal("userInternalId", [user.sequence.to_string()]));
    let db = context.db()?;
    base::resolve_cursor(&db, "memberships", &mut queries, "Membership").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let memberships: Vec<Membership> = documents::all(&db.find("memberships", queries, PermissionType::Read).await?);
    let total = if include_total { db.count("memberships", filters, Some(LIMIT_COUNT)).await? } else { 0 };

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
