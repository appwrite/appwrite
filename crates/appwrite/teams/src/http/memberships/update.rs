use utopia_database::{Database, Document, Role, Value};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Membership, Team, User};
use appwrite_core::database::reported;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Route};
use appwrite_core::response::MembershipModel;
use appwrite_core::{Error, ErrorType, Result, ok, params};

use super::Privacy;
use crate::WRITE;
use crate::http::teams::get::team_or_404;
use crate::http::write::Roles;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    membership_id: param!("membershipId", Uid, "Membership ID."),
    roles: param!("roles", Roles, "An array of strings. Use this param to set the user's roles in the team. A role can be any string. Learn more about [roles and permissions](https://appwrite.io/docs/permissions). Maximum of 100 roles are allowed, each 81 characters long."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/teams/:teamId/memberships/:membershipId",
    name: "updateTeamMembership",
    sdk: "updateMembership",
    scopes: WRITE,
    summary: "Update team membership",
    description: "Modify the roles of a team member. Only team members with the owner role have access to this endpoint. Learn more about [roles and permissions](https://appwrite.io/docs/permissions).\n",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("membership")],
    event: "teams.[teamId].memberships.[membershipId].update",
    audit: Audit { event: "membership.update", resource: "team/{request.teamId}" },
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        // The membership must belong to this team before its roles can change.
        team_id,
        membership_id,
        roles,
    } = params;

    let team = team_or_404(context, &team_id).await?;
    let db = context.db()?;
    let membership = documents::get::<Membership>(&db, "memberships", &membership_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::MembershipNotFound))?;
    if !membership.belongs_to(&team) {
        return Err(Error::new(ErrorType::TeamMembershipMismatch));
    }
    let profile = documents::get::<User>(&db, "users", &membership.user_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::UserNotFound))?;
    let console = context.project().is_console();
    let owner = db.authorization().has_role(&Role::team(team.id.as_str(), "owner").to_string());
    if !owner && !context.is_key() && (console || !context.is_privileged()) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "User is not allowed to modify roles"));
    }

    let mut changes = Document::default();
    changes.put("roles", utopia_database::value::list(roles.iter().map(|role| Value::from(role.as_str()))));
    let check_owners = console && !roles.iter().any(|role| role == "owner");

    context.commit();
    let updated = change_roles(&db, &team, &membership, &profile.id, changes, check_owners).await?;
    reported(db.purge_cached_document("users", &profile.id)).await?;
    context.event_param("userId", profile.id.clone());
    context.event_param("teamId", team.id.clone());
    context.event_param("membershipId", updated.id.clone());

    let privacy = Privacy::of(context).for_membership(context, &updated);
    let name = profile.name.as_deref().filter(|_| privacy.user_name).unwrap_or_default();
    let email = profile.email.as_deref().filter(|_| privacy.user_email).unwrap_or_default();
    let team_name = team.name.as_deref().unwrap_or_default();
    Ok(context.ok(&MembershipModel::new(&updated, name, email, team_name, context.render())))
}

/// Serialize console demotions on the team. Check the locked membership and
/// count up to two owners before changing it, so a refusal has no writes.
async fn change_roles(
    db: &Database,
    team: &Team,
    membership: &Membership,
    user_id: &str,
    changes: Document,
    check_owners: bool,
) -> Result<Membership> {
    Box::pin(db.with_transaction(|| {
        let changes = changes.clone();
        Box::pin(async move {
            if check_owners {
                let locked = db.get_document("teams", &team.id, Vec::new(), true).await?;
                if locked.is_empty() || Team::from(&locked).sequence != team.sequence {
                    return Ok(Err(Error::new(ErrorType::TeamNotFound)));
                }
            }
            let locked = db.get_document("memberships", &membership.id, Vec::new(), true).await?;
            let current = Membership::from(&locked);
            if locked.is_empty() || current.user_internal_id != membership.user_internal_id || !current.belongs_to(team)
            {
                return Ok(Err(Error::new(ErrorType::MembershipNotFound)));
            }
            if check_owners && current.is_confirmed_owner() {
                let count = db.count("memberships", Membership::confirmed_owners(team), Some(2)).await?;
                if count < 2 {
                    return Ok(Err(Error::with_message(
                        ErrorType::MembershipDowngradeProhibited,
                        "There must be at least one owner in the organization.",
                    )));
                }
            }
            let updated = db.update_document("memberships", &membership.id, changes).await?;
            db.silent(db.purge_cached_document("users", user_id)).await?;
            Ok(Ok(Membership::from(&updated)))
        })
    }))
    .await?
}
