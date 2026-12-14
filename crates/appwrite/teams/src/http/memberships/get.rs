//! `GET /v1/teams/:teamId/memberships/:membershipId`: `Modules/Teams/Http/Memberships/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Membership};
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::{Privacy, Shown, members, names_user};
use crate::READ;
use crate::http::teams::get::team_or_404;

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId/memberships/:membershipId",
    name: "getTeamMembership",
    sdk: "getMembership",
    scopes: READ,
    action: action
);

/// `GET /v1/teams/:teamId/memberships/:membershipId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let team_id = context.required_str("teamId", &uid())?;
    let membership_id = context.required_str("membershipId", &uid())?;
    let team = team_or_404(context, &team_id).await?;

    let db = context.db()?;
    let membership = documents::get::<Membership>(&db, "memberships", &membership_id)
        .await?
        .filter(names_user)
        .ok_or_else(|| Error::new(ErrorType::MembershipNotFound))?;
    if membership.team_internal_id != team.sequence.to_string() {
        return Err(Error::new(ErrorType::TeamMembershipMismatch));
    }

    let privacy = Privacy::of(context).for_membership(context, &membership);
    let members = if privacy.any() { members(&db, &[membership.user_id.as_str()]).await? } else { Default::default() };
    let shown = Shown::of(members.get(&membership.user_id), privacy);
    let team_name = team.name.clone().unwrap_or_default();
    Ok(context.ok(&shown.model(&membership, &team_name, context.render())))
}
