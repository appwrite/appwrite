//! The sign-in of a person a directory describes and has proved the password of: the project's own
//! authority on who its users are, so its address counts as verified and the account follows the
//! directory's name, email and phone. An edition that reads a directory calls it.

use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Kind, Query, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::bus::events::EmailVerified;
use appwrite_core::database::documents::{Attributes, User};
use appwrite_core::database::{filters, users};
use appwrite_core::platform::{ActionContext, BoxFuture};
use appwrite_core::validators::Phone;
use appwrite_core::{Error, ErrorType, Result};
use utopia_validators::object::Validator;

use crate::base::{self, Issued, owner_permissions, user_role};
use crate::identities::{self, ParsedEmail, Person, any, php_empty};

/// A person as the directory describes them. The email, name and phone may be empty.
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub email: String,
    pub name: String,
    pub phone: String,
}

/// Signs `entry` of the directory `provider` in for `duration` seconds: into the account linked to
/// it, the one with its address, else a new one. Whoever is signed in already is left alone.
pub async fn sign_in(
    context: &mut ActionContext<'_>,
    provider: &str,
    entry: &Entry,
    duration: i64,
) -> Result<Response> {
    let device = context.auth_device().await?;
    let person = Person { provider, uid: &entry.id, email: &entry.email, verified: true, name: &entry.name };
    let search = |id: &str, email: &str| {
        [id, email, entry.name.as_str()].into_iter().filter(|text| !php_empty(text)).collect::<Vec<_>>().join(" ")
    };
    // Boxed: the sign-in's own future is as deep as the compiler's recursion limit follows.
    let resolving: BoxFuture<'_, _> = Box::pin(identities::resolve(context, &person, search));
    let resolved = resolving.await?.map_err(Error::new)?;
    let mut user = resolved.user;
    // A claim has dispatched its event already.
    let was_verified = resolved.document.is_none() && user.email_verification == Some(true);

    context.authorization().add_role(&user_role(&user.id));
    context.authorization().add_role("users");
    if user.status == Some(false) {
        return Err(Error::new(ErrorType::UserBlocked));
    }

    let db = context.db()?;
    context.commit();
    // The account follows the directory first, so the identity only records an address the account
    // actually moved to.
    let refreshing: BoxFuture<'_, Result<bool>> = Box::pin(refresh(context, &db, &mut user, entry));
    let mut changes = Document::default();
    if refreshing.await? {
        changes.put("providerEmail", Value::from(entry.email.as_str()));
    }
    let attributes = Document::default();
    let linked = identities::write_identity(&db, &user, provider, &entry.id, &entry.email, &attributes, &changes).await;
    let conflict = match linked {
        Ok(Ok(_)) => None,
        Ok(Err(conflict)) => Some(conflict),
        // The identity is linked to another user.
        Err(error) if error.is_a(Kind::Duplicate) => Some(ErrorType::UserAlreadyExists),
        Err(error) => return Err(error.into()),
    };
    if let Some(conflict) = conflict {
        identities::drop_new_user(context, resolved.document.as_ref(), resolved.target.as_ref()).await?;
        return Err(Error::new(conflict));
    }

    let secret = proofs::session_secret();
    let expire = Timestamp::now().add_seconds(duration);
    let mut session =
        base::new_session(context, &user, device.as_ref(), provider, &["password"], &secret, expire).await?;
    session.put("$permissions", owner_permissions(&user.id));
    session.put("providerUid", Value::from(entry.id.as_str()));
    let session = db.create_document("sessions", session).await?;
    db.purge_cached_document("users", &user.id).await?;

    let issued = Issued { user: user.clone(), session: session.clone(), secret, expire };
    let response = base::respond(context, issued, device).await?;
    if !was_verified && user.email_verification == Some(true) {
        context.dispatch(&EmailVerified { user: user.clone() }).await;
    }
    base::session_created(context, &user, &session).await;
    Ok(response)
}

/// Gives `user` the entry's name, email and phone. A change another account blocks is skipped:
/// refusing would lock the person out over someone else's account and tell the caller that the
/// address has one. Whether the account's email is the directory's.
async fn refresh(context: &ActionContext<'_>, db: &Database, user: &mut User, entry: &Entry) -> Result<bool> {
    if !entry.name.is_empty() && user.name.as_deref() != Some(entry.name.as_str()) {
        let mut changes = Document::default();
        changes.put("name", Value::from(entry.name.as_str()));
        db.update_document("users", &user.id, changes).await?;
        user.name = Some(entry.name.clone());
    }
    // A verified address or number of an account with MFA is a second factor. This request has not
    // passed MFA, so whoever can edit the entry must not move it.
    let mfa = user.mfa == Some(true);
    let email_is_factor = mfa && user.email_verification == Some(true);
    let follows = entry.email.is_empty() || refresh_email(context, db, user, &entry.email, !email_is_factor).await?;

    let phone_is_factor = mfa && user.phone_verification == Some(true);
    if !entry.phone.is_empty()
        && user.phone.as_deref() != Some(entry.phone.as_str())
        && !phone_is_factor
        && Phone::default().is_valid(&serde_json::Value::from(entry.phone.as_str()))
        && !target_taken(db, user, &entry.phone).await?
    {
        // Not verified: the directory vouches for who the person is, not for who answers the phone.
        let mut changes = Document::default();
        changes.put("phone", Value::from(entry.phone.as_str()));
        changes.put("phoneVerification", Value::Bool(false));
        change_address(db, user, "phone", &entry.phone, changes).await?;
    }
    Ok(follows)
}

/// Moves the account to the directory's address. `false`, changing nothing, when another account
/// has it, or when the account holds another one and must not move.
async fn refresh_email(
    context: &ActionContext<'_>,
    db: &Database,
    user: &mut User,
    provider_email: &str,
    can_move: bool,
) -> Result<bool> {
    let parsed =
        ParsedEmail::parse(context, provider_email, true).ok_or_else(|| Error::new(ErrorType::GeneralInvalidEmail))?;
    // Already the account's address, in the form it stores it.
    if user.email.as_ref().is_some_and(|email| parsed.emails.contains(email)) {
        return Ok(true);
    }
    if !can_move {
        return Ok(false);
    }
    let emails = parsed.emails.iter().map(String::as_str).collect::<Vec<_>>();
    let holders = vec![Query::equal("email", emails), Query::not_equal("$id", user.id.clone())];
    let identities = vec![
        Query::equal("providerEmail", [provider_email]),
        Query::not_equal("userInternalId", user.sequence.to_string()),
    ];
    if any(db, "users", holders).await?
        || !db.find_one("identities", identities).await?.is_empty()
        || target_taken(db, user, &parsed.email).await?
    {
        return Ok(false);
    }
    if let Some(refusal) = parsed.policy(context) {
        return Err(Error::new(refusal));
    }
    let mut changes = Document::default();
    changes.put("email", Value::from(parsed.email.as_str()));
    changes.put("emailVerification", Value::Bool(true));
    parsed.apply(&mut changes);
    change_address(db, user, "email", &parsed.email, changes).await
}

/// Whether another user has a messaging target for `identifier`.
async fn target_taken(db: &Database, user: &User, identifier: &str) -> Result<bool> {
    let queries = vec![Query::equal("identifier", [identifier])];
    let target = db.authorization().skip(db.find_one("targets", queries)).await?;
    Ok(!target.is_empty() && target.string_or_empty("userInternalId") != user.sequence)
}

/// `channel` (`email` or `phone`) moves to `address` with `changes`, under the user row lock: its
/// messaging target follows, or is made, and the proofs of the old address are voided. `user`
/// becomes the changed row. `false` when another account took the address since it was checked.
async fn change_address(
    db: &Database,
    user: &mut User,
    channel: &'static str,
    address: &str,
    changes: Document,
) -> Result<bool> {
    let unchecked = db.authorization();
    let kind = if channel == "phone" { "sms" } else { "email" };
    let changed = Box::pin(db.with_transaction(|| {
        let (db, unchecked) = (db.clone(), unchecked.clone());
        let (id, address, changes) = (user.id.clone(), address.to_owned(), changes.clone());
        Box::pin(async move {
            let current = unchecked.skip(db.get_document("users", &id, Vec::new(), true)).await?;
            if current.is_empty() {
                return Ok(None);
            }
            let previous = current.string(channel);
            let mut updated = db.update_document("users", &id, changes).await?;
            let targets = filters::sub_query(&db, "subQueryTargets", &updated).await?;
            updated.put("targets", targets);
            let mut user = User::from(&updated);
            let held = |identifier: &str| previous.as_deref() == Some(identifier);
            let old = user.targets.iter_mut().find(|target| target.provider_type == kind && held(&target.identifier));
            if let Some(target) = old {
                let mut moved = Document::default();
                moved.put("identifier", Value::from(address.as_str()));
                unchecked.skip(db.update_document("targets", &target.id, moved)).await?;
                target.identifier = address.clone();
            } else {
                db.create_document("targets", users::new_target(&user, kind, &address)).await?;
            }
            if !held(&address) {
                unchecked.skip(User::void_address_proofs(&db, &user.sequence, channel)).await?;
            }
            Ok(Some(user))
        })
    }))
    .await;
    match changed {
        Ok(Some(changed)) => *user = changed,
        Ok(None) => return Err(Error::new(ErrorType::UserNotFound)),
        Err(error) if error.is_a(Kind::Duplicate) => return Ok(false),
        Err(error) => return Err(error.into()),
    }
    db.purge_cached_document("users", &user.id).await?;
    Ok(true)
}
