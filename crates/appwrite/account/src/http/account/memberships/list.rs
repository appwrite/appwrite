//! `GET /v1/account/memberships`: `Modules/Account/Http/Account/Memberships/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::documents::{self, Attributes, Membership};
use appwrite_core::database::memberships::team_names;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::{MembershipListModel, MembershipModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::ACCOUNT;

pub const ROUTE: Route = route!(
    GET "/v1/account/memberships",
    name: "listMemberships",
    sdk: "listMemberships",
    scopes: ACCOUNT,
    action: action
);

/// `GET /v1/account/memberships`: the caller's own, also while impersonating.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::MEMBERSHIPS)?;
    let include_total = context.optional_bool("total", true)?;
    let user = context.user.as_ref();
    let sequence = user.map(|user| user.sequence).unwrap_or_default().to_string();
    let user_name = user.and_then(|user| user.name.clone()).unwrap_or_default();
    let user_email = user.and_then(|user| user.email.clone()).unwrap_or_default();
    queries.push(Query::equal("userInternalId", [sequence.as_str()]));

    let db = context.db()?;
    if let Some(id) = cursor_id(&queries)? {
        let cursor = db.get_document("memberships", &id, Vec::new(), false).await?;
        if cursor.is_empty() || cursor.string_or_empty("userInternalId") != sequence {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Membership '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let memberships: Vec<Membership> = documents::all(&db.find("memberships", queries, PermissionType::Read).await?);
    let team_ids: Vec<&str> = memberships.iter().map(|membership| membership.team_id.as_str()).collect();
    let team_names = team_names(&db, &team_ids).await?;
    let total = if include_total { db.count("memberships", filters, Some(LIMIT_COUNT)).await? } else { 0 };

    let render = context.render();
    let memberships: Vec<MembershipModel<'_>> = memberships
        .iter()
        .zip(&team_names)
        .map(|(membership, team_name)| MembershipModel::new(membership, &user_name, &user_email, team_name, render))
        .collect();
    Ok(context.ok(&MembershipListModel { total, memberships }))
}
