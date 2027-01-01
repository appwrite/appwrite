//! `GET /v1/teams/:teamId/memberships/:membershipId`: `Modules/Teams/Http/Memberships/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Membership};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use super::{Privacy, Shown, members};
use crate::READ;
use crate::http::teams::get::team_or_404;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    membership_id: param!("membershipId", Uid, "Membership ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId/memberships/:membershipId",
    name: "getTeamMembership",
    sdk: "getMembership",
    scopes: READ,
    summary: "Get team membership",
    description: "Get a team member by the membership unique id. All team members have read access for this resource. Hide sensitive attributes from the response by toggling membership privacy in the Console.",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("membership")],
    serve: Rust(action)
);

/// `GET /v1/teams/:teamId/memberships/:membershipId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    get_membership(context, &params.team_id, &params.membership_id).await
}

/// Read one membership after resolving the team for the caller.
pub async fn get_membership(context: &mut ActionContext<'_>, team_id: &str, membership_id: &str) -> Result<Response> {
    let team = team_or_404(context, team_id).await?;

    let db = context.db()?;
    let membership = documents::get::<Membership>(&db, "memberships", membership_id)
        .await?
        .filter(Membership::names_user)
        .ok_or_else(|| Error::new(ErrorType::MembershipNotFound))?;
    if !membership.belongs_to(&team) {
        return Err(Error::new(ErrorType::TeamMembershipMismatch));
    }

    let privacy = Privacy::of(context).for_membership(context, &membership);
    let members = if privacy.any() { members(&db, &[membership.user_id.as_str()]).await? } else { Default::default() };
    let shown = Shown::of(members.get(&membership.user_id), privacy);
    let team_name = team.name.clone().unwrap_or_default();
    Ok(context.ok(&shown.model(&membership, &team_name, context.render())))
}
