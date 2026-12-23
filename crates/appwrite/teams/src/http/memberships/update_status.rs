use appwrite_core::auth::{proofs, session::new_session, token_verify};
use appwrite_core::bus::events::EmailVerified;
use appwrite_core::database::{
    documents::{self, Membership, Team, User},
    users::owner_permissions,
};
use appwrite_core::platform::params::{RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Audit, Limit, Part, Route};
use appwrite_core::response::MembershipModel;
use appwrite_core::{Error, ErrorType, Result, ok, params};
use futures_util::FutureExt;
use utopia_database::{Database, Document, Kind, Role, Value, datetime::Timestamp};
use utopia_http::Response;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    membership_id: param!("membershipId", Uid, "Membership ID."),
    user_id: param!("userId", Uid, "User ID."),
    secret: param!("secret", RequiredText(256), "Secret key."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/teams/:teamId/memberships/:membershipId/status",
    name: "updateTeamMembershipStatus",
    sdk: "updateMembershipStatus",
    scopes: &["public"],
    summary: "Update team membership status",
    description: "Use this endpoint to allow a user to accept an invitation to join a team after being redirected back to your app from the invitation email received by the user.\n\nIf the request is successful, a session for the user is automatically created.\n",
    group: "memberships",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("membership")],
    event: "teams.[teamId].memberships.[membershipId].update.status",
    audit: Audit { event: "membership.update", resource: "team/{request.teamId}" },
    abuse: &[Limit::attempts(&[Part::Ip, Part::Url], 10, 3600)],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        // Verify the invitation against both path IDs before issuing a session.
        team_id,
        membership_id,
        user_id,
        secret,
    } = params;

    let db = context.db()?;
    let invitation = documents::get::<Membership>(&db, "memberships", &membership_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::MembershipNotFound))?;
    let team = db
        .authorization()
        .skip(documents::get::<Team>(&db, "teams", &team_id))
        .await?
        .ok_or_else(|| Error::new(ErrorType::TeamNotFound))?;
    let target = context.roles_user().filter(|user| !user.id.is_empty());
    check_invitation(&invitation, &team, &user_id, &secret, target)?;
    let signed_in = target.is_some();
    let user = match target {
        Some(user) => user.clone(),
        None => documents::get::<User>(&db, "users", &user_id).await?.ok_or_else(|| invite_mismatch(None))?,
    };
    if !invitation.is_member(&user) || user.id != user_id {
        return Err(invite_mismatch(target));
    }
    if invitation.confirm == Some(true) {
        return Err(Error::new(ErrorType::MembershipAlreadyConfirmed));
    }

    let session = if signed_in { None } else { Some(prepare_session(context, &user).await?) };
    let console = context.project().is_console();
    context.authorization().add_role(&Role::user(&user_id, "").to_string());

    context.commit();
    let Acceptance { confirmed, claimed, verified_email } =
        accept(&db, &team, &user, &membership_id, &secret, session.as_ref(), console).await?;
    db.purge_cached_document("users", &user.id).await?;
    if let Some(verified) = verified_email {
        context.dispatch(&EmailVerified { user: verified }).await;
    }
    if claimed && !context.is_shadow() {
        context.mqtt_revoke(&user.id).await;
        context.realtime_sessions_deleted(&user.id).await;
    }
    context.event_param("userId", user_id);
    context.event_param("teamId", team.id.clone());
    context.event_param("membershipId", membership_id);

    let mut response = context.ok(&MembershipModel::new(
        &confirmed,
        user.name.as_deref().unwrap_or_default(),
        user.email.as_deref().unwrap_or_default(),
        team.name.as_deref().unwrap_or_default(),
        context.render(),
    ));
    if let Some(session) = session {
        context.fallback_session(&mut response, &session.encoded);
        context.set_cookies(&mut response, &context.store().key, &session.encoded, session.expire.unix());
        // PHP populates targetUser for the audit and event at shutdown, an API key's event too.
        // Leave an existing session and its impersonator intact.
        context.events().actor = Some(user.message_payload());
        context.set_user(user);
    }
    Ok(response)
}

// Only the effective caller can supply the address in this error. A
// signed-out request must not learn the address attached to the invite.
fn invite_mismatch(target: Option<&User>) -> Error {
    let email = target.and_then(|user| user.email.as_deref()).unwrap_or_default();
    Error::with_message(ErrorType::TeamInviteMismatch, format!("Invite does not belong to current user ({email})"))
}

fn check_invitation(
    invitation: &Membership,
    team: &Team,
    user_id: &str,
    secret: &str,
    target: Option<&User>,
) -> Result<()> {
    if !invitation.belongs_to(team) {
        return Err(Error::new(ErrorType::TeamMembershipMismatch));
    }
    if !token_verify(secret, invitation.secret.as_deref().unwrap_or_default()) {
        return Err(Error::new(ErrorType::TeamInvalidSecret));
    }
    if user_id != invitation.user_id {
        return Err(invite_mismatch(target));
    }
    Ok(())
}

struct PendingSession {
    document: Document,
    encoded: String,
    expire: Timestamp,
}

async fn prepare_session(context: &ActionContext<'_>, user: &User) -> Result<PendingSession> {
    let secret = proofs::session_secret();
    let expire =
        Timestamp::now().add_seconds(context.project().auth_int("duration", proofs::TOKEN_EXPIRATION_LOGIN_LONG));
    let mut document = new_session(context, user, None, "email", &[], &secret, expire).await?;
    document.put("$permissions", owner_permissions(&user.id));
    Ok(PendingSession { document, encoded: proofs::session_store(&user.id, &secret)?, expire })
}

struct Acceptance {
    confirmed: Membership,
    claimed: bool,
    verified_email: Option<User>,
}

/// Recheck the invitation under the user's address-change lock. A retry
/// starts with fresh documents and no state from a previous claim.
async fn accept(
    db: &Database,
    team: &Team,
    user: &User,
    id: &str,
    secret: &str,
    session: Option<&PendingSession>,
    console: bool,
) -> Result<Acceptance> {
    let target = session.is_none().then_some(user);
    Box::pin(db.with_transaction(|| {
        Box::pin(async {
            let auth = db.authorization();
            let row = auth.skip(db.get_document("users", &user.id, Vec::new(), true)).await?;
            let mut locked = User::from(&row);
            if row.is_empty() || locked.sequence != user.sequence {
                return Ok(Err(invite_mismatch(target)));
            }
            // Match Invitation::store's lock order. A deleted team can leave
            // invitations behind while another team claims its public ID.
            let row = auth.skip(db.get_document("teams", &team.id, Vec::new(), true)).await?;
            let locked_team = Team::from(&row);
            if row.is_empty() || locked_team.sequence != team.sequence {
                return Ok(Err(Error::new(ErrorType::TeamNotFound)));
            }
            let row = auth.skip(db.get_document("memberships", id, Vec::new(), true)).await?;
            let current = Membership::from(&row);
            if row.is_empty() || !current.is_member(&locked) {
                return Ok(Err(Error::new(ErrorType::MembershipNotFound)));
            }
            if current.confirm == Some(true) {
                return Ok(Err(Error::new(ErrorType::MembershipAlreadyConfirmed)));
            }
            if let Err(error) = check_invitation(&current, &locked_team, &locked.id, secret, target) {
                return Ok(Err(error));
            }
            let email = locked.email.as_deref().filter(|value| !value.is_empty());
            let phone = locked.phone.as_deref().filter(|value| !value.is_empty());
            let proof = match (email, phone) {
                (Some(value), None) => {
                    Some(("emailVerification", "email", value.to_owned(), locked.email_verification))
                }
                (None, Some(value)) => {
                    Some(("phoneVerification", "phone", value.to_owned(), locked.phone_verification))
                }
                _ => None,
            };
            if session.is_some() && locked.minimum_factors() > 1 {
                return Ok(Err(Error::new(ErrorType::UserMoreFactorsRequired)));
            }
            if session.is_some() && proof.is_none() {
                return Ok(Err(Error::with_message(ErrorType::UserUnauthorized, "Sign in to accept this invitation.")));
            }
            let mut changes = Document::default();
            changes.put("confirm", Value::Bool(true));
            changes.put("joined", Timestamp::now().into());
            let updated = db.update_document("memberships", id, changes).await?;
            auth.skip(db.increase_document_attribute("teams", &locked_team.id, "total", Value::from(1), None)).await?;
            let mut claimed = false;
            let mut verified_email = None;
            if let Some((attribute, provider, address, verified)) = proof {
                if session.is_some() && verified != Some(true) {
                    let proven = if provider == "phone" { "sms" } else { "email" };
                    auth.skip(locked.revoke_credentials(db, console, proven).boxed())
                        .await
                        .map_err(|_| utopia_database::Error::new(Kind::Exception, "Credential revocation failed"))?;
                    claimed = true;
                }
                let mut changes = Document::default();
                changes.put(attribute, Value::Bool(true));
                let saved = auth.skip(db.update_document("users", &user.id, changes)).await?;
                if provider == "email" && verified != Some(true) {
                    verified_email = Some(User::from(&saved));
                }
                if let Some(session) = session {
                    let mut document = session.document.clone();
                    document.put("provider", Value::from(provider));
                    document.put("providerUid", Value::from(address.as_str()));
                    document.put("factors", documents::strings(&[provider.to_owned()]));
                    db.create_document("sessions", document).await?;
                }
            }
            Ok(Ok(Acceptance { confirmed: Membership::from(&updated), claimed, verified_email }))
        })
    }))
    .await?
}
