//! What an external sign-in does to the account it lands on (`Utopia/Database/Documents/User.php`
//! and `Modules/Account/Base.php`): the claim of an account by the verified owner of its address,
//! the checks that the account is still the one the request read, the identity it links, and
//! the undoing of a sign-in whose link did not hold.

use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Kind, PermissionType, Query, Value};

use appwrite_core::auth::proofs;
use appwrite_core::bus::events::EmailVerified;
use appwrite_core::database::documents::{self, Attributes, User};
use appwrite_core::database::users::Metadata;
use appwrite_core::platform::{ActionContext, AuditData, AuditEvent};
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{new_user, store_user};

/// `APP_LIMIT_USERS`.
const LIMIT_USERS: i64 = 10_000;

type DbResult<T> = utopia_database::Result<T>;

/// What `new Email($providerEmail)` tells of a provider's address, and the address an account
/// keeps of it (`parseEmail()`): its local part canonical when the project wants canonical
/// addresses and the provider verified it, its domain the provider's.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParsedEmail {
    /// The address to store.
    pub email: String,
    /// The addresses an existing account may have it as.
    pub emails: Vec<String>,
    pub canonical: Option<String>,
    pub is_canonical: Option<bool>,
    pub is_corporate: Option<bool>,
    pub is_disposable: Option<bool>,
    pub is_free: Option<bool>,
    /// The local part was made canonical.
    pub canonicalize: bool,
}

impl ParsedEmail {
    /// `$emailMetadata` before a provider's address is parsed: every attribute `null`.
    pub(crate) fn unparsed(email: &str) -> Self {
        Self { email: email.to_owned(), emails: vec![email.to_owned()], ..Self::default() }
    }

    /// `None` where PHP's `Email` throws (`GENERAL_INVALID_EMAIL`).
    pub(crate) fn parse(context: &ActionContext<'_>, provider_email: &str, verified: bool) -> Option<Self> {
        let meta = Metadata::parse(provider_email)?;
        let canonical = meta.canonical.clone().unwrap_or_default();
        let canonicalize = context.plan_allows("supportsCanonicalEmailValidation")
            && context.project().auth_bool("canonicalEmails", false)
            && verified;
        let lower = provider_email.to_lowercase();
        let email = if canonicalize {
            let local = canonical.split('@').next().unwrap_or("");
            let domain = lower.split_once('@').map(|(_, domain)| domain).unwrap_or("");
            format!("{local}@{domain}")
        } else {
            provider_email.to_owned()
        };
        // Matched by the provider's own address only, never by a cross-domain canonical form.
        let mut emails: Vec<String> = Vec::new();
        for candidate in [email.clone(), provider_email.to_owned(), lower] {
            if !php_empty(&candidate) && !emails.contains(&candidate) {
                emails.push(candidate);
            }
        }
        Some(Self {
            is_canonical: Some(email.to_lowercase() == canonical),
            canonical: Some(canonical),
            is_corporate: meta.is_corporate,
            is_disposable: meta.is_disposable,
            is_free: meta.is_free,
            emails,
            email,
            canonicalize,
        })
    }

    /// The first email policy the address breaks (`assertEmailPolicy()`), each where the plan
    /// supports it.
    pub(crate) fn policy(&self, context: &ActionContext<'_>) -> Option<ErrorType> {
        let project = context.project();
        let on = |flag: &str, setting: &str| context.plan_allows(flag) && project.auth_bool(setting, false);
        if on("supportsDisposableEmailValidation", "disposableEmails") && self.is_disposable == Some(true) {
            return Some(ErrorType::UserEmailDisposable);
        }
        // A canonical local part was already applied, keeping the provider's domain.
        if on("supportsCanonicalEmailValidation", "canonicalEmails")
            && self.is_canonical == Some(false)
            && !self.canonicalize
        {
            return Some(ErrorType::UserEmailNotCanonical);
        }
        if on("supportsFreeEmailValidation", "freeEmails") && self.is_free == Some(true) {
            return Some(ErrorType::UserEmailFree);
        }
        if on("supportsCorporateEmailValidation", "corporateEmails") && self.is_corporate != Some(true) {
            return Some(ErrorType::UserEmailNotCorporate);
        }
        None
    }

    /// The `emailCanonical` and `emailIs*` attributes.
    pub(crate) fn apply(&self, document: &mut Document) {
        let flag = |b: Option<bool>| b.map(Value::Bool).unwrap_or(Value::Null);
        document.put("emailCanonical", self.canonical.as_deref().map(Value::from).unwrap_or(Value::Null));
        document.put("emailIsCanonical", flag(self.is_canonical));
        document.put("emailIsCorporate", flag(self.is_corporate));
        document.put("emailIsDisposable", flag(self.is_disposable));
        document.put("emailIsFree", flag(self.is_free));
    }
}

/// A document key as text.
fn key_text(key: utopia_database::value::KeyRef<'_>) -> String {
    match key {
        utopia_database::value::KeyRef::Int(index) => index.to_string(),
        utopia_database::value::KeyRef::Str(bytes) => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// PHP `empty()` of a string.
pub(crate) fn php_empty(text: &str) -> bool {
    text.is_empty() || text == "0"
}

/// `(new Email($a))->getDomain() === (new Email($b))->getDomain()`; `None` where `Email` throws.
pub(crate) fn same_domain(a: &str, b: &str) -> Option<bool> {
    let a = utopia_emails::Email::new(a).ok()?;
    let b = utopia_emails::Email::new(b).ok()?;
    Some(a.domain() == b.domain())
}

/// `User::claim($dbForProject, $user, $project)` for a proven email address: under the user row
/// lock, an account whose address is still the one read and not yet verified has every other
/// way in revoked and the address verified. `user` becomes the locked row. Whether it revoked.
pub(crate) async fn claim(context: &mut ActionContext<'_>, user: &mut User) -> Result<bool> {
    let db = context.db()?;
    let console = context.project().is_console();
    let address = user.email.clone();
    let id = user.id.clone();
    let unchecked = db.authorization();
    context.commit();
    let outcome = unchecked
        .skip(Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let id = id.clone();
            let address = address.clone();
            async move {
                let locked = db.get_document("users", &id, Vec::new(), true).await?;
                if locked.is_empty() {
                    return Ok(None);
                }
                let mut held = User::from(&locked);
                // The proof covers the address read, not one the account moved to since. A blocked
                // account keeps its credentials.
                if held.email != address || held.status == Some(false) {
                    return Ok(Some((held, false)));
                }
                let mut claimed = false;
                if held.email_verification != Some(true) {
                    held.revoke_credentials(&db, console, "email").await?;
                    let mut verified = Document::default();
                    verified.put("emailVerification", Value::Bool(true));
                    db.update_document("users", &id, verified).await?;
                    claimed = true;
                }
                held.email_verification = Some(true);
                Ok(Some((held, claimed)))
            }
        })))
        .await?;
    Ok(match outcome {
        Some((held, claimed)) => {
            *user = held;
            claimed
        }
        None => false,
    })
}

/// Who the provider says signs in.
pub(crate) struct Person<'a> {
    pub provider: &'a str,
    /// The provider's ID of the person.
    pub uid: &'a str,
    pub email: &'a str,
    /// The provider verified the address.
    pub verified: bool,
    pub name: &'a str,
}

/// The account a sign-in lands on.
pub(crate) struct Resolved {
    pub user: User,
    /// The account's document and email target, when this sign-in created them.
    pub document: Option<Document>,
    pub target: Option<Document>,
    /// The ID of the identity the account was found through.
    pub ground: Option<String>,
}

/// The check that finds the identity, or its address, with a user other than the caller it would
/// be linked to.
pub(crate) async fn linked_elsewhere(
    db: &utopia_database::Database,
    caller: &User,
    provider: &str,
    uid: &str,
    email: &str,
) -> Result<Option<&'static str>> {
    let sequence = caller.sequence.to_string();
    let queries = vec![
        Query::equal("provider", [provider]),
        Query::equal("providerUid", [uid]),
        Query::not_equal("userInternalId", sequence.clone()),
    ];
    if !db.find_one("identities", queries).await?.is_empty() {
        return Ok(Some("caller_identity"));
    }
    if php_empty(email) {
        return Ok(None);
    }
    let queries = vec![Query::equal("providerEmail", [email]), Query::not_equal("userInternalId", sequence)];
    if !db.find_one("identities", queries).await?.is_empty() {
        return Ok(Some("caller_address"));
    }
    let queries = vec![Query::equal("email", [email]), Query::not_equal("$id", caller.id.clone())];
    Ok(any(db, "users", queries).await?.then_some("caller_address"))
}

/// `resolveUser()`: the account the identity belongs to, the one with the address the provider
/// verified, the one an identity with the address belongs to, else a new one, its `search` made of
/// its ID and address. `Err` inside is the refusal.
pub(crate) async fn resolve(
    context: &mut ActionContext<'_>,
    person: &Person<'_>,
    search: impl Fn(&str, &str) -> String + Send + Sync,
) -> Result<std::result::Result<Resolved, ErrorType>> {
    let found = |user: User, ground: Option<String>| Resolved { user, document: None, target: None, ground };
    let db = context.db()?;
    let queries = vec![Query::equal("provider", [person.provider]), Query::equal("providerUid", [person.uid])];
    let identity = db.find_one("identities", queries).await?;
    if !identity.is_empty() {
        let user = db.get_document("users", &identity.string_or_empty("userId"), Vec::new(), false).await?;
        if !user.is_empty() {
            return Ok(Ok(found(User::from(&user), Some(identity.id().to_owned()))));
        }
    }

    let parsed = if php_empty(person.email) {
        ParsedEmail::unparsed(person.email)
    } else {
        match ParsedEmail::parse(context, person.email, person.verified) {
            Some(parsed) => parsed,
            None => return Ok(Err(ErrorType::GeneralInvalidEmail)),
        }
    };
    let email = parsed.email.as_str();

    // An account with the address.
    if !php_empty(email) {
        let emails = parsed.emails.iter().map(String::as_str).collect::<Vec<_>>();
        let user = db.find_one("users", vec![Query::equal("email", emails)]).await?;
        if !user.is_empty() {
            if !person.verified {
                return Ok(Err(ErrorType::GeneralBadRequest));
            }
            let mut adopted = User::from(&user);
            let address = adopted.email.clone().unwrap_or_default();
            // The provider verified this address, or its canonical form on the same domain:
            // proving an unverified address claims the account.
            let same = same_domain(&address, person.email)
                .ok_or_else(|| Error::internal("The account's address is not a valid email."))?;
            if same {
                let claimed = claim(context, &mut adopted).await?;
                if adopted.email.clone().unwrap_or_default() != address {
                    return Ok(Err(ErrorType::GeneralBadRequest));
                }
                if claimed {
                    db.purge_cached_document("users", &adopted.id).await?;
                    // The claim is what verified the address.
                    context.dispatch(&EmailVerified { user: adopted.clone() }).await;
                    context.mqtt_revoke(&adopted.id).await;
                    // Before the request's own event, which would reach the registrant with
                    // the claimant's data.
                    context.realtime_sessions_deleted(&adopted.id).await;
                }
            }
            // `canAdoptByEmail()`: not an account that requires a second factor.
            if adopted.minimum_factors() >= 2 {
                return Ok(Err(ErrorType::UserMoreFactorsRequired));
            }
            return Ok(Ok(found(adopted, None)));
        }
    }

    // An account whose identity has the address.
    if !php_empty(person.email) {
        let identity = db.find_one("identities", vec![Query::equal("providerEmail", [person.email])]).await?;
        if !identity.is_empty() {
            if !person.verified {
                return Ok(Err(ErrorType::GeneralBadRequest));
            }
            let user = db.get_document("users", &identity.string_or_empty("userId"), Vec::new(), false).await?;
            if !user.is_empty() {
                let adopted = User::from(&user);
                if adopted.minimum_factors() >= 2 {
                    return Ok(Err(ErrorType::UserMoreFactorsRequired));
                }
                return Ok(Ok(found(adopted, Some(identity.id().to_owned()))));
            }
        }
    }

    let limit = context.project().auth_int("limit", 0);
    if limit != 0 && db.count("users", Vec::new(), Some(LIMIT_USERS)).await? >= limit {
        return Ok(Err(ErrorType::UserCountExceeded));
    }
    if !php_empty(email)
        && let Some(kind) = parsed.policy(context)
    {
        return Ok(Err(kind));
    }
    let id = appwrite_core::database::unique_id();
    let proof = proofs::proof();
    let now = Value::from(Timestamp::now());
    let mut document = new_user(&id);
    document.put("email", if php_empty(email) { Value::Null } else { Value::from(email) });
    document.put("emailVerification", Value::Bool(!php_empty(email) && person.verified));
    document.put("status", Value::Bool(true));
    document.put("password", Value::Null);
    document.put("hash", Value::from(proof.name()));
    document.put("hashOptions", proofs::hash_options(proof.as_ref()));
    document.put("passwordUpdate", Value::Null);
    document.put("registration", now.clone());
    document.put("reset", Value::Bool(false));
    document.put("name", Value::from(person.name));
    document.put("mfa", Value::Bool(false));
    document.put("prefs", Value::Object(Default::default()));
    document.put("sessions", Value::Null);
    document.put("tokens", Value::Null);
    document.put("memberships", Value::Null);
    document.put("authenticators", Value::Null);
    document.put("search", Value::from(search(&id, email).as_str()));
    document.put("accessedAt", now);
    parsed.apply(&mut document);
    let document = match store_user(context, document).await {
        Ok(document) => document,
        Err(error) if error.kind == ErrorType::UserAlreadyExists => return Ok(Err(error.kind)),
        Err(error) => return Err(error),
    };
    let user = User::from(&document);
    let mut target = None;
    if !php_empty(email) {
        let address = appwrite_core::database::users::new_target(&user, "email", email);
        target = match db.create_document("targets", address).await {
            Ok(target) => Some(target),
            Err(error) if error.is_a(Kind::Duplicate) => return Ok(Err(ErrorType::UserAlreadyExists)),
            Err(error) => return Err(error.into()),
        };
    }
    Ok(Ok(Resolved { user, document: Some(document), target, ground: None }))
}

/// `backfillEmail()`: gives `user`, who has no address, the provider's. The address, for the
/// caller to store and to reserve the target of; `Err` inside is the refusal.
pub(crate) async fn backfill(
    context: &mut ActionContext<'_>,
    user: &mut User,
    email: &str,
    verified: bool,
) -> Result<std::result::Result<String, ErrorType>> {
    let Some(parsed) = ParsedEmail::parse(context, email, verified) else {
        return Ok(Err(ErrorType::GeneralInvalidEmail));
    };
    let emails = parsed.emails.iter().map(String::as_str).collect::<Vec<_>>();
    let queries = vec![Query::equal("email", emails), Query::not_equal("$id", user.id.clone())];
    if any(&context.db()?, "users", queries).await? {
        return Ok(Err(ErrorType::UserAlreadyExists));
    }
    if let Some(kind) = parsed.policy(context) {
        return Ok(Err(kind));
    }
    user.email = Some(parsed.email.clone());
    // Never downgraded: only ever promoted to verified.
    user.email_verification = Some(user.email_verification == Some(true) || verified);
    user.email_canonical = parsed.canonical;
    user.email_is_canonical = parsed.is_canonical;
    user.email_is_corporate = parsed.is_corporate;
    user.email_is_disposable = parsed.is_disposable;
    user.email_is_free = parsed.is_free;
    Ok(Ok(parsed.email))
}

/// The address of `user` and what is recorded of it ([`ADDRESS`]).
pub(crate) fn put_address(document: &mut Document, user: &User) {
    let text = |value: &Option<String>| value.as_deref().map(Value::from).unwrap_or(Value::Null);
    let flag = |value: Option<bool>| value.map(Value::Bool).unwrap_or(Value::Null);
    document.put("email", text(&user.email));
    document.put("emailVerification", flag(user.email_verification));
    document.put("emailCanonical", text(&user.email_canonical));
    document.put("emailIsCanonical", flag(user.email_is_canonical));
    document.put("emailIsCorporate", flag(user.email_is_corporate));
    document.put("emailIsDisposable", flag(user.email_is_disposable));
    document.put("emailIsFree", flag(user.email_is_free));
}

/// The account attributes a sign-in may change, as they stood (the snapshot `revertSignIn()`
/// puts back).
pub(crate) fn snapshot_document(user: &User) -> Document {
    let mut snapshot = Document::default();
    snapshot.put("$id", Value::from(user.id.as_str()));
    snapshot.put("status", user.status.map(Value::Bool).unwrap_or(Value::Null));
    snapshot.put("name", user.name.as_deref().map(Value::from).unwrap_or(Value::Null));
    put_address(&mut snapshot, user);
    snapshot
}

/// `User::lockUnchanged($dbForProject, $snapshot, $grounds)`: takes the user row lock, and holds
/// whether the account still has the addresses, verifications and MFA the request read, and
/// what it got in through (a session or an identity) still exists.
pub(crate) async fn lock_unchanged(
    db: &utopia_database::Database,
    snapshot: &User,
    grounds: &[(&'static str, String)],
) -> DbResult<bool> {
    let unchecked = db.authorization();
    let locked = unchecked.skip(db.get_document("users", &snapshot.id, Vec::new(), true)).await?;
    if locked.is_empty() || locked.boolean("status") == Some(false) {
        return Ok(false);
    }
    let held = User::from(&locked);
    if held.email.unwrap_or_default() != snapshot.email.clone().unwrap_or_default()
        || held.phone.unwrap_or_default() != snapshot.phone.clone().unwrap_or_default()
    {
        return Ok(false);
    }
    let flags = |user: &User| {
        [user.email_verification.unwrap_or(false), user.phone_verification.unwrap_or(false), user.mfa.unwrap_or(false)]
    };
    if flags(&User::from(&locked)) != flags(snapshot) {
        return Ok(false);
    }
    for (collection, id) in grounds {
        if unchecked.skip(db.get_document(collection, id, Vec::new(), true)).await?.is_empty() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `User::reserveEmailTarget($dbForProject, $user, $email)`: the email target of an address the
/// sign-in fills in, unless the account has it already. Another user's target is a duplicate.
pub(crate) async fn reserve_email_target(
    db: &utopia_database::Database,
    user: &User,
    email: &str,
) -> DbResult<Option<Document>> {
    let existing = db.authorization().skip(db.find_one("targets", vec![Query::equal("identifier", [email])])).await?;
    if !existing.is_empty() {
        if existing.string_or_empty("userInternalId") != user.sequence {
            return Err(utopia_database::Error::new(
                Kind::Duplicate,
                "The address is already a target of another user",
            ));
        }
        return Ok(None);
    }
    db.create_document("targets", appwrite_core::database::users::new_target(user, "email", email)).await.map(Some)
}

/// The account attributes an address carries with it.
const ADDRESS: [&str; 7] = [
    "email",
    "emailVerification",
    "emailCanonical",
    "emailIsCanonical",
    "emailIsCorporate",
    "emailIsDisposable",
    "emailIsFree",
];

/// `User::revertSignIn($dbForProject, $snapshot, $changes, $target)`: under the user row lock,
/// what the sign-in changed goes back where nothing changed it since. The address and what is
/// recorded of it go back together or not at all, and with them the target reserved for it.
pub(crate) async fn revert_sign_in(
    db: &utopia_database::Database,
    snapshot: &Document,
    changes: &Document,
    target: Option<&Document>,
) -> DbResult<()> {
    let unchecked = db.authorization();
    let locked = unchecked.skip(db.get_document("users", snapshot.id(), Vec::new(), true)).await?;
    if locked.is_empty() {
        return Ok(());
    }
    let unchanged = |key: &str| locked.get(key) == changes.get(key);
    let keys: Vec<String> = changes.keys().map(key_text).collect();
    let address: Vec<&String> = keys.iter().filter(|key| ADDRESS.contains(&key.as_str())).collect();
    let release = !address.is_empty() && address.iter().all(|key| unchanged(key));
    let mut revert = Document::default();
    let mut any = false;
    for key in &keys {
        let before = snapshot.get(key).cloned().unwrap_or(Value::Null);
        if Some(&before) == changes.get(key) {
            continue;
        }
        let revertible = if ADDRESS.contains(&key.as_str()) { release } else { unchanged(key) };
        if revertible {
            revert.put(key.clone(), before);
            any = true;
        }
    }
    if any {
        unchecked.skip(db.update_document("users", locked.id(), revert)).await?;
    }
    if let Some(target) = target
        && (address.is_empty() || release)
    {
        unchecked
            .skip(async {
                if !db.get_document("targets", target.id(), Vec::new(), false).await?.is_empty() {
                    db.delete_document("targets", target.id()).await?;
                }
                Ok::<(), utopia_database::Error>(())
            })
            .await?;
    }
    Ok(())
}

/// `identityEmailTaken()`: another user's identity has `email`.
async fn identity_email_taken(db: &utopia_database::Database, email: &str, user_internal_id: &str) -> DbResult<bool> {
    if email.is_empty() {
        return Ok(false);
    }
    let queries =
        vec![Query::equal("providerEmail", [email]), Query::not_equal("userInternalId", user_internal_id.to_owned())];
    Ok(!db.find_one("identities", queries).await?.is_empty())
}

/// `User::confirmIdentity($dbForProject, $identity)`: the link holds unless another user's
/// identity has its address, in which case it is deleted.
pub(crate) async fn confirm_identity(db: &utopia_database::Database, identity: &Document) -> DbResult<bool> {
    let email = identity.string_or_empty("providerEmail");
    if !identity_email_taken(db, &email, &identity.string_or_empty("userInternalId")).await? {
        return Ok(true);
    }
    db.authorization().skip(db.delete_document("identities", identity.id())).await?;
    Ok(false)
}

/// `writeIdentity()`: the identity `(provider, provider_uid)` of `user` updated with `changes`
/// when it exists, else created with `attributes`. The created identity, or `None`; `Err` with
/// `Ok(GENERAL_BAD_REQUEST)` inside when another user's identity has the address.
pub(crate) async fn write_identity(
    db: &utopia_database::Database,
    user: &User,
    provider: &str,
    provider_uid: &str,
    provider_email: &str,
    attributes: &Document,
    changes: &Document,
) -> DbResult<std::result::Result<Option<Document>, ErrorType>> {
    let sequence = user.sequence.to_string();
    let identity = db
        .find_one(
            "identities",
            vec![
                Query::equal("userInternalId", [sequence.as_str()]),
                Query::equal("provider", [provider]),
                Query::equal("providerUid", [provider_uid]),
            ],
        )
        .await?;
    if !identity.is_empty() {
        if !changes.is_empty() {
            db.update_document("identities", identity.id(), changes.clone()).await?;
        }
        return Ok(Ok(None));
    }
    let mut identity = Document::default();
    identity.put("$id", Value::from(appwrite_core::database::unique_id().as_str()));
    identity.put("$permissions", appwrite_core::database::users::user_permissions(&user.id));
    identity.put("userInternalId", documents::internal_id(&user.sequence));
    identity.put("userId", Value::from(user.id.as_str()));
    identity.put("provider", Value::from(provider));
    identity.put("providerUid", Value::from(provider_uid));
    identity.put("providerEmail", Value::from(provider_email));
    for (key, value) in attributes.iter() {
        identity.put(key_text(key), value.clone());
    }
    // `User::linkIdentity()`: the ordinary conflict is refused without writing a row.
    if identity_email_taken(db, provider_email, &sequence).await? {
        return Ok(Err(ErrorType::GeneralBadRequest));
    }
    let created = db.create_document("identities", identity).await?;
    if !confirm_identity(db, &created).await? {
        return Ok(Err(ErrorType::GeneralBadRequest));
    }
    Ok(Ok(Some(created)))
}

/// The audit details of a sign-in through `provider`, and the `identity.create` audit of the
/// identity it linked, if it linked one.
pub(crate) fn audit_sign_in(context: &mut ActionContext<'_>, method: &str, provider: &str, linked: Option<&Document>) {
    let events = context.events();
    events.audit_data = AuditData { method: method.to_owned(), provider: provider.to_owned(), ..AuditData::default() };
    if let Some(identity) = linked {
        events.audit_events.push(AuditEvent {
            event: "identity.create",
            resource: format!("identity/{}", identity.id()),
            data: AuditData {
                provider: identity.string_or_empty("provider"),
                provider_email: identity.string_or_empty("providerEmail"),
                ..AuditData::default()
            },
        });
    }
}

/// `dropNewUser()`: the user and email target a sign-in created, deleted when what it went on to
/// link did not hold.
pub(crate) async fn drop_new_user(
    context: &mut ActionContext<'_>,
    user: Option<&Document>,
    target: Option<&Document>,
) -> Result<()> {
    let Some(user) = user else { return Ok(()) };
    let db = context.db()?;
    db.authorization()
        .skip(async {
            if let Some(target) = target {
                db.delete_document("targets", target.id()).await?;
            }
            db.delete_document("users", user.id()).await?;
            Ok::<(), utopia_database::Error>(())
        })
        .await?;
    context.forget_user(user.id());
    Ok(())
}

/// `$dbForProject->find($collection, $queries)` is not empty.
pub(crate) async fn any(db: &utopia_database::Database, collection: &str, queries: Vec<Query>) -> Result<bool> {
    Ok(!db.find(collection, queries, PermissionType::Read).await?.is_empty())
}
