use crate::http::teams::get::team_or_404;
use appwrite_core::database::documents::{self, Membership, Team, User};
use appwrite_core::database::reported;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Route};
use appwrite_core::response::MembershipModel;
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::{Database, Document, Kind, Query, Value};
use utopia_http::Response;

use crate::WRITE;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    membership_id: param!("membershipId", Uid, "Membership ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/teams/:teamId/memberships/:membershipId",
    name: "deleteTeamMembership",
    sdk: "deleteMembership",
    scopes: WRITE,
    summary: "Delete team membership",
    description: "This endpoint allows a user to leave a team or for a team owner to delete the membership of any other team member. You can also use this endpoint to delete a user membership even if it is not accepted.",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "teams.[teamId].memberships.[membershipId].delete",
    audit: Audit { event: "membership.delete", resource: "team/{request.teamId}" },
    serve: Rust(action)
);

const LAST_OWNER: &str = "There must be at least one owner in the organization.";

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        // Both path IDs must refer to the same team.
        team_id,
        membership_id,
    } = params;

    let db = context.db()?;
    let membership = documents::get::<Membership>(&db, "memberships", &membership_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::TeamInviteNotFound))?;
    let profile = documents::get::<User>(&db, "users", &membership.user_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::UserNotFound))?;
    let team = team_or_404(context, &team_id).await?;
    if !membership.belongs_to(&team) {
        return Err(Error::new(ErrorType::TeamMembershipMismatch));
    }

    context.commit();
    let removed = remove_member(context, &db, &team, &membership, &profile).await?;
    reported(db.purge_cached_document("users", &profile.id)).await?;
    context.event_param("teamId", team.id.clone());
    context.event_param("userId", profile.id.clone());
    context.event_param("membershipId", removed.id.clone());
    context.event_payload(&MembershipModel::new(&removed, "", "", "", context.render()));

    Ok(context.no_content())
}

/// Lock the team before the membership, as in role changes. A refusal after
/// deletion must abort the transaction so it also restores the member count.
async fn remove_member(
    context: &ActionContext<'_>,
    db: &Database,
    team: &Team,
    membership: &Membership,
    profile: &User,
) -> Result<Membership> {
    let result = Box::pin(db.with_transaction(|| {
        Box::pin(async {
            let row = db.get_document("teams", &team.id, Vec::new(), true).await?;
            let locked = Team::from(&row);
            if row.is_empty() || locked.sequence != team.sequence {
                return Ok(Err(Error::new(ErrorType::TeamNotFound)));
            }
            let row = db.authorization().skip(db.get_document("memberships", &membership.id, Vec::new(), true)).await?;
            let current = Membership::from(&row);
            if row.is_empty() || !current.belongs_to(&locked) || current.user_internal_id != profile.sequence {
                return Ok(Err(Error::new(ErrorType::TeamInviteNotFound)));
            }
            if let Err(error) = context.validate_membership_delete(db, &locked, profile).await {
                return Ok(Err(error));
            }
            if !db.delete_document("memberships", &current.id).await? {
                return Ok(Err(Error::new(ErrorType::TeamInviteNotFound)));
            }
            if context.project().is_console()
                && current.is_confirmed_owner()
                && db.count("memberships", Membership::confirmed_owners(&locked), Some(1)).await? == 0
            {
                return Err(utopia_database::Error::new(Kind::Restricted, LAST_OWNER));
            }
            if current.confirm == Some(true) && locked.total > 0 {
                db.authorization()
                    .skip(db.decrease_document_attribute(
                        "teams",
                        &locked.id,
                        "total",
                        Value::from(1),
                        Some(Value::from(0)),
                    ))
                    .await?;
            }
            if locked.user_internal_id.as_deref() == Some(current.user_internal_id.as_str()) {
                replace_primary(db, &locked).await?;
            }
            db.silent(db.purge_cached_document("users", &profile.id)).await?;
            Ok(Ok(current))
        })
    }))
    .await;
    match result {
        Err(error) if error.kind() == Kind::Restricted && error.message() == LAST_OWNER => {
            Err(Error::with_message(ErrorType::MembershipDeletionProhibited, LAST_OWNER))
        }
        other => other?,
    }
}

async fn replace_primary(db: &Database, team: &Team) -> utopia_database::Result<()> {
    let queries = vec![Membership::for_team(team), Query::equal("confirm", [true])];
    let successor = db.find_one("memberships", queries).await?;
    if !successor.is_empty() {
        let mut changes = Document::default();
        for field in ["userId", "userInternalId"] {
            changes.put(field, successor.get(field).cloned().unwrap_or_default());
        }
        db.update_document("teams", &team.id, changes).await?;
    }
    Ok(())
}
