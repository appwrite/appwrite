use serde_json::Value as Json;
use utopia_database::{Database, Document, Kind, Permission, Query, Role, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::{
    documents::{self, Attributes, Membership, Team, User},
    unique_id, users,
};
use appwrite_core::mail::{self, LinkMail};
use appwrite_core::platform::params::{OptionalEmail, OptionalUid, Text, Uid};
use appwrite_core::platform::{ActionContext, Audit, Limit, Part, Route};
use appwrite_core::response::MembershipModel;
use appwrite_core::{Error, ErrorType, Result, params};

use crate::WRITE;
use crate::http::teams::get::team_or_404;
use crate::http::write::{Kind as InputKind, Optional, Roles};

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    email: param!("email", OptionalEmail, "Email of the new team member."),
    user_id: param!("userId", OptionalUid, "ID of the user to be added to a team."),
    phone: param!("phone", Optional(InputKind::Phone), "Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
    roles: param!("roles", Roles, "Array of strings. Use this param to set the user roles in the team. A role can be any string. Learn more about [roles and permissions](https://appwrite.io/docs/permissions). Maximum of 100 roles are allowed, each 81 characters long."),
    url: param!("url", Optional(InputKind::Redirect), "URL to redirect the user back to your app from the invitation email. This parameter is not required when an API key is supplied. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
    name: param!("name", Text(128, ""), "Name of the new team member. Max length: 128 chars."),
    membership_id: param!("membershipId", Optional(InputKind::CustomId), "Membership ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/teams/:teamId/memberships",
    name: "createTeamMembership",
    sdk: "createMembership",
    scopes: WRITE,
    summary: "Create team membership",
    description: "Invite a new member to join your team. Provide an ID for existing users, or invite unregistered users using an email or phone number. If initiated from a Client SDK, Appwrite will send an email or sms with a link to join the team to the invited user, and an account will be created for them if one doesn't exist. If initiated from a Server SDK, the new member will be added automatically to the team.\n\nYou only need to provide one of a user ID, email, or phone number. Appwrite will prioritize accepting the user ID > email > phone number if you provide more than one of these parameters.\n\nUse the `url` parameter to redirect the user from the invitation email to your app. After the user is redirected, use the [Update Team Membership Status](https://appwrite.io/docs/references/cloud/client-web/teams#updateMembershipStatus) endpoint to allow the user to accept the invitation to the team. \n\nPlease note that to avoid a [Redirect Attack](https://github.com/OWASP/CheatSheetSeries/blob/master/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.md) Appwrite will accept the only redirect URLs under the domains you have added as a platform on the Appwrite Console.\n",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[(201, "membership")],
    event: "teams.[teamId].memberships.[membershipId].create",
    audit: Audit { event: "membership.create", resource: "team/{request.teamId}" },
    abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        // A supplied user ID takes priority over email and phone.
        team_id,
        email,
        user_id,
        phone,
        roles,
        url,
        name,
        membership_id,
    } = params;

    let immediate = context.is_key() || context.is_privileged();
    if !immediate && url.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, "URL is required"));
    }
    if user_id.is_empty() && email.is_empty() && phone.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "At least one of userId, email, or phone is required",
        ));
    }
    if !immediate && context.config().smtp_host.is_empty() {
        return Err(Error::new(ErrorType::GeneralSmtpDisabled));
    }
    let team = team_or_404(context, &team_id).await?;
    let db = context.db()?;
    let owner = context.authorization().has_role(&Role::team(team.id.as_str(), "owner").to_string());
    if !owner && !context.is_key() && (context.project().is_console() || !context.is_privileged()) {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "User is not allowed to send invitations for this team",
        ));
    }

    let mut address = Address::new(email, phone, name);
    let existing = address.resolve(context, &db, &user_id).await?;
    let created = existing.is_none();
    let user = match existing {
        Some(user) => user,
        None => register(context, &db, &address, immediate).await?,
    };
    let invite = Invitation::new(membership_id, roles, immediate)?;

    context.commit();
    let membership = match invite.store(&db, &team, &user, &address).await {
        Err(error) if created && error.kind == ErrorType::MembershipAlreadyExists => {
            if remove_unused(&db, &user).await? {
                context.forget_user(&user.id);
            }
            return Err(error);
        }
        result => result?,
    };
    if immediate {
        db.purge_cached_document("users", &user.id).await?;
    } else {
        invite.deliver(context, &team, &user, &membership, &address, &url).await?;
    }
    context.event_param("teamId", team.id.clone());
    context.event_param("userId", user.id.clone());
    context.event_param("membershipId", membership.id.clone());

    let privacy = super::Privacy::of(context).for_membership(context, &membership);
    let name = user.name.as_deref().filter(|_| privacy.user_name).unwrap_or_default();
    let email = user.email.as_deref().filter(|_| privacy.user_email).unwrap_or_default();
    let team_name = team.name.as_deref().unwrap_or_default();
    Ok(context.created(&MembershipModel::new(&membership, name, email, team_name, context.render())))
}

struct Address {
    email: String,
    phone: String,
    name: String,
}

impl Address {
    fn new(email: String, phone: String, name: String) -> Self {
        let email = email.to_ascii_lowercase();
        let name = if name.is_empty() { email.clone() } else { name };
        Self { email, phone, name }
    }

    async fn resolve(&mut self, context: &ActionContext<'_>, db: &Database, id: &str) -> Result<Option<User>> {
        if !id.is_empty() {
            let user = documents::get::<User>(db, "users", id)
                .await?
                .ok_or_else(|| Error::with_message(ErrorType::UserNotFound, "User with given userId doesn't exist."))?;
            if !self.email.is_empty() && user.email.as_ref() != Some(&self.email) {
                return Err(Error::with_message(ErrorType::UserAlreadyExists, "Given userId and email doesn't match"));
            }
            if !self.phone.is_empty() && user.phone.as_ref() != Some(&self.phone) {
                return Err(Error::with_message(ErrorType::UserAlreadyExists, "Given userId and phone doesn't match"));
            }
            self.email = user.email.clone().unwrap_or_default();
            self.phone = user.phone.clone().unwrap_or_default();
            if let Some(name) = user.name.as_ref().filter(|name| !name.is_empty()) {
                self.name.clone_from(name);
            }
            return Ok(Some(user));
        }
        let by = |field: &'static str, value: &str| db.find_one("users", vec![Query::equal(field, [value.to_owned()])]);
        let mut row =
            if self.email.is_empty() { by("phone", &self.phone).await? } else { by("email", &self.email).await? };
        if row.is_empty()
            && !self.email.is_empty()
            && context.plan_allows("supportsCanonicalEmailValidation")
            && context.project().auth_bool("canonicalEmails", false)
            && let Some(canonical) = users::Metadata::of(Some(&self.email)).canonical
            && let (Some((local, _)), Some((_, domain))) = (canonical.split_once('@'), self.email.split_once('@'))
        {
            let unaliased = format!("{local}@{domain}");
            if unaliased != self.email {
                row = by("email", &unaliased).await?;
            }
        }
        if row.is_empty() {
            return Ok(None);
        }
        let user = User::from(&row);
        if !self.phone.is_empty() && user.phone.as_ref() != Some(&self.phone) {
            return Err(Error::with_message(ErrorType::UserAlreadyExists, "Given email and phone doesn't match"));
        }
        Ok(Some(user))
    }
}

async fn register(context: &mut ActionContext<'_>, db: &Database, address: &Address, immediate: bool) -> Result<User> {
    if !immediate && !context.project().is_console() {
        context.check_user_limit(false).await?;
    }
    if users::identity_email_taken(db, &address.email, None).await? {
        return Err(Error::new(ErrorType::UserEmailAlreadyExists));
    }
    let metadata = users::Metadata::of(Some(&address.email));
    context.check_email_policy(&metadata)?;
    let id = unique_id();
    let hash = proofs::hash_password(proofs::session_secret()).await?;
    let proof = proofs::proof();
    let mut row = Document::default();
    let owner = Role::user(id.as_str(), "");
    row.put("$id", Value::from(id.as_str()));
    row.put(
        "$permissions",
        documents::strings(&[
            Permission::read(&Role::any()),
            Permission::read(&owner),
            Permission::update(&owner),
            Permission::delete(&owner),
        ]),
    );
    row.put("email", documents::text((!address.email.is_empty()).then_some(address.email.as_str())));
    row.put("phone", documents::text((!address.phone.is_empty()).then_some(address.phone.as_str())));
    row.put("emailVerification", Value::Bool(false));
    row.put("status", Value::Bool(true));
    row.put("password", Value::from(hash.as_str()));
    row.put("hash", Value::from(proof.name()));
    row.put("hashOptions", proofs::hash_options(&*proof));
    row.put("passwordUpdate", Value::Null);
    row.put("registration", utopia_database::datetime::Timestamp::now().into());
    row.put("reset", Value::Bool(false));
    row.put("name", Value::from(address.name.as_str()));
    row.put("prefs", Value::Object(Default::default()));
    row.put("search", Value::from(format!("{id} {} {}", address.email, address.name).as_str()));
    metadata.apply(&mut row);

    context.commit();
    let auth = db.authorization();
    let row = match auth.skip(db.create_document("users", row)).await {
        Ok(row) => row,
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserAlreadyExists)),
        Err(error) => return Err(error.into()),
    };
    context.user_created(db, &row).await?;
    let user = User::from(&row);
    for (provider, identifier) in [("email", &address.email), ("sms", &address.phone)] {
        if identifier.is_empty() {
            continue;
        }
        let target = users::new_target(&user, provider, identifier);
        if let Err(error) = auth.skip(db.create_document("targets", target)).await {
            if !error.is_a(Kind::Duplicate) {
                return Err(error.into());
            }
            let existing =
                auth.skip(db.find_one("targets", vec![Query::equal("identifier", [identifier.as_str()])])).await?;
            let old = existing.string_or_empty("userId");
            if !existing.is_empty() && auth.skip(db.get_document("users", &old, Vec::new(), false)).await?.is_empty() {
                auth.skip(db.update_document("targets", existing.id(), users::new_target(&user, provider, identifier)))
                    .await?;
            }
        }
    }
    db.purge_cached_document("users", &id).await?;
    Ok(user)
}

/// Whether the user is gone.
async fn remove_unused(db: &Database, user: &User) -> Result<bool> {
    // A competing invite may already have adopted the newly registered user.
    // Take the same user lock as store before checking and removing it.
    Box::pin(db.with_transaction(|| {
        Box::pin(async {
            let auth = db.authorization();
            let current = auth.skip(db.get_document("users", &user.id, Vec::new(), true)).await?;
            if current.is_empty() || current.sequence_text() != user.sequence {
                return Ok(true);
            }
            let queries = vec![Membership::for_user(user)];
            let unused = auth.skip(db.count("memberships", queries.clone(), Some(1))).await? == 0;
            if unused {
                auth.skip(db.delete_documents("targets", queries, utopia_database::database::BATCH_SIZE, None)).await?;
                auth.skip(db.delete_document("users", &user.id)).await?;
            }
            Ok(unused)
        })
    }))
    .await
    .map_err(Error::from)
}

struct Invitation {
    id: String,
    roles: Vec<String>,
    immediate: bool,
    secret: String,
    hash: String,
}

impl Invitation {
    fn new(id: String, roles: Vec<String>, immediate: bool) -> Result<Self> {
        let id = if id.is_empty() || id == "unique()" { unique_id() } else { id };
        let secret = proofs::session_secret();
        let hash = proofs::token_hash(&secret)?;
        Ok(Self { id, roles, immediate, secret, hash })
    }

    fn document(&self, team: &Team, user: &User) -> Document {
        let member = Role::user(user.id.as_str(), "");
        let owner = Role::team(team.id.as_str(), "owner");
        let mut row = Document::default();
        row.put("$id", Value::from(self.id.as_str()));
        row.put(
            "$permissions",
            documents::strings(&[
                Permission::read(&Role::any()),
                Permission::update(&member),
                Permission::update(&owner),
                Permission::delete(&member),
                Permission::delete(&owner),
            ]),
        );
        row.put("userId", Value::from(user.id.as_str()));
        row.put("userInternalId", documents::internal_id(&user.sequence));
        row.put("teamId", Value::from(team.id.as_str()));
        row.put("teamInternalId", documents::internal_id(&team.sequence));
        row.put("roles", documents::strings(&self.roles));
        row.put("confirm", Value::Bool(self.immediate));
        row.put("search", Value::from(format!("{} {}", self.id, user.id).as_str()));
        row
    }

    /// The user lock serializes address changes and competing invitations.
    /// Resends rotate the proof without rewriting the existing roles.
    async fn store(&self, db: &Database, team: &Team, user: &User, address: &Address) -> Result<Membership> {
        let result = Box::pin(db.with_transaction(|| {
            Box::pin(async {
                let auth = db.authorization();
                let locked = auth.skip(db.get_document("users", &user.id, Vec::new(), true)).await?;
                if locked.is_empty() || locked.sequence_text() != user.sequence {
                    return Ok(Err(Error::new(ErrorType::UserNotFound)));
                }
                if !self.immediate {
                    let field = if address.email.is_empty() { "phone" } else { "email" };
                    let expected = if address.email.is_empty() { &user.phone } else { &user.email };
                    if locked.string(field).as_ref() != expected.as_ref() {
                        return Ok(Err(Error::with_message(
                            ErrorType::GeneralBadRequest,
                            "The invitee address changed while the invitation was being sent. Send it again.",
                        )));
                    }
                }
                let current = db.get_document("teams", &team.id, Vec::new(), true).await?;
                if current.is_empty() || current.sequence_text() != team.sequence {
                    return Ok(Err(Error::new(ErrorType::TeamNotFound)));
                }
                let existing =
                    db.find_one("memberships", vec![Membership::for_user(user), Membership::for_team(team)]).await?;
                let new = existing.is_empty();
                if !new {
                    let locked = auth.skip(db.get_document("memberships", existing.id(), Vec::new(), true)).await?;
                    let prior = Membership::from(&locked);
                    if locked.is_empty()
                        || !prior.belongs_to(team)
                        || !prior.is_member(user)
                        || prior.confirm != Some(false)
                    {
                        return Ok(Err(Error::new(ErrorType::MembershipAlreadyConfirmed)));
                    }
                }
                let mut row = if new { self.document(team, user) } else { Document::default() };
                row.put("secret", Value::from(self.hash.as_str()));
                row.put("invited", utopia_database::datetime::Timestamp::now().into());
                if self.immediate {
                    row.put("joined", utopia_database::datetime::Timestamp::now().into());
                    row.put("confirm", Value::Bool(true));
                }
                let write = async {
                    if new {
                        db.create_document("memberships", row).await
                    } else {
                        db.update_document("memberships", existing.id(), row).await
                    }
                };
                let stored = if self.immediate { auth.skip(write).await? } else { write.await? };
                if self.immediate {
                    auth.skip(db.increase_document_attribute("teams", &team.id, "total", Value::from(1), None)).await?;
                }
                Ok(Ok(Membership::from(&stored)))
            })
        }))
        .await;
        match result {
            Err(error) if error.is_a(Kind::Duplicate) => Err(Error::new(ErrorType::MembershipAlreadyExists)),
            result => result?,
        }
    }

    async fn deliver(
        &self,
        context: &mut ActionContext<'_>,
        team: &Team,
        user: &User,
        membership: &Membership,
        address: &Address,
        url: &str,
    ) -> Result<()> {
        let name = team.name.as_deref().unwrap_or_default();
        let redirect = appwrite_core::template::with_query(
            url,
            &[
                ("membershipId", &membership.id),
                ("userId", &user.id),
                ("secret", &self.secret),
                ("teamId", &team.id),
                ("teamName", name),
            ],
        );
        if !address.email.is_empty() {
            let mut base = mail::base_template(context.project())
                .ok_or_else(|| Error::with_message(ErrorType::GeneralBadRequest, "Invalid template path"))?;
            if !context.config().asset(&format!("app/config/locale/templates/{base}.tpl")).is_file() {
                base = "email-base".to_owned();
            }
            let mut message = mail::link_mail(
                context,
                LinkMail {
                    kind: "invitation",
                    template: "invitation",
                    base: &base,
                    email: user.email.as_deref().unwrap_or_default(),
                    name: user.name.as_deref().unwrap_or_default(),
                    user: Json::String(address.name.clone()),
                    redirect: &redirect,
                    heading: false,
                },
            )?;
            let owner = context.user().and_then(|owner| owner.name.clone());
            message.variables.insert("owner".into(), owner.map(Json::String).unwrap_or_default());
            message.variables.insert("team".into(), Json::String(name.to_owned()));
            message.custom_mail_options = if base == mail::BRANDED {
                mail::platform_sender(&context.mail_platform())
            } else {
                Default::default()
            };
            context.enqueue_mail_required(&message).await?;
        } else if !address.phone.is_empty() {
            if context.config().sms_provider.is_empty() {
                return Err(Error::with_message(ErrorType::GeneralPhoneDisabled, "Phone provider not configured"));
            }
            let content = context.template_file("sms-base.tpl")?.param("{{token}}", &redirect, false).render();
            let sms = mail::sms(context.project(), &unique_id(), &content, &address.phone);
            context.enqueue_required(&context.config().queue_messaging, &sms).await?;
            if let Some(code) = appwrite_core::validators::calling_code(&address.phone) {
                context.metric(&format!("auth.method.phone.{code}"), 1);
            }
            context.metric("auth.method.phone", 1);
        }
        Ok(())
    }
}
