//! Shared domain steps of the Users module (`Users\Base`).

use async_trait::async_trait;
use utopia_auth::Hash;
use utopia_database::Permission;
use utopia_database::Role;
use utopia_database::database::Callback;
use utopia_database::datetime::Timestamp;
use utopia_database::value::list;
use utopia_database::{Database, Document, Kind, Query, Value};

use appwrite_core::database::documents::{self, Attributes, User, text};
use appwrite_core::database::filters;
use appwrite_core::database::reported;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

pub use appwrite_core::auth::proofs::{hash_options, hash_password, proof, session_store, token_hash};
pub use appwrite_core::database::users::{
    Metadata, create_target, identity_email_taken, new_target, owner_permissions, target_by_identifier,
};

/// `ID::unique()` for `unique()`, else the id given.
pub fn id_or_unique(id: String) -> String {
    if id == "unique()" { appwrite_core::database::unique_id() } else { id }
}

/// The `subQueryAuthenticators` filter.
pub const AUTHENTICATORS: &str = "subQueryAuthenticators";
/// The `subQueryTargets` filter: the user model's `targets`.
pub const TARGETS: &str = "subQueryTargets";
/// The `subQuerySessions` filter.
pub const SESSIONS: &str = "subQuerySessions";

/// The user sub-query filters (`APP_USERS_SUBQUERIES`) other than `keep`.
pub(crate) fn skipped(keep: &[&str]) -> Vec<String> {
    filters::USERS_SUBQUERIES.iter().filter(|f| !keep.contains(f)).map(|f| (*f).to_owned()).collect()
}

/// `getDocument('users', $userId)`, or `user_not_found`: the whole document,
/// sub-queries included, as PHP reads it, so a miss fills PHP's cache entry.
pub async fn load_user(db: &Database, id: &str) -> Result<User> {
    let user = documents::load_user(db, id).await?;
    user.ok_or_else(|| Error::new(ErrorType::UserNotFound))
}

/// The user an action changes, running only the sub-queries in `keep`, or
/// `user_not_found`. A hit serves PHP's whole entry; a miss reads less and
/// fills nothing, and the change purges the entry anyway.
pub async fn load_for_change(db: &Database, id: &str, keep: &[&str]) -> Result<User> {
    let skipped = skipped(keep);
    let user = db.skip_filters(Some(skipped.as_slice()), documents::load_user(db, id)).await?;
    user.ok_or_else(|| Error::new(ErrorType::UserNotFound))
}

/// `updateDocument('users', $id, $updates)`: the user as stored, decoded
/// with the sub-queries in `keep` (the response's `targets`, and what the
/// action reads from it). The update runs none ([`load_user`]): it would
/// run them on its locked read of the user too. The kept ones run once on
/// its result, as its decode would.
pub async fn store_user(db: &Database, id: &str, updates: Document, keep: &[&str]) -> Result<User> {
    let skipped = skipped(&[]);
    let mut updated = db.skip_filters(Some(skipped.as_slice()), db.update_document("users", id, updates)).await?;
    if updated.is_empty() {
        return Err(Error::new(ErrorType::UserNotFound));
    }
    for filter in keep {
        let value = filters::sub_query(db, filter, &updated).await?;
        updated.put(sub_query_attribute(filter), value);
    }
    Ok(User::from(&updated))
}

/// [`update_user`] under the user lock that recovery requests take: the
/// user's recovery tokens are deleted and the update made in one
/// transaction, so no recovery lands between the two
/// (`User::deleteRecoveryTokens`). The user's sessions and challenges are
/// deleted in it too, unless the project keeps them
/// (`User::invalidateAuthentication`).
pub async fn update_password(context: &mut ActionContext<'_>, user: &User, updates: Document) -> Result<User> {
    let db = context.db()?;
    let skipped = skipped(&[]);
    let id = user.id.clone();
    let sequence = user.sequence.to_string();
    let invalidate = context.project().auth_bool("invalidateSessions", true);
    context.commit();
    let updated = Box::pin(reported(db.with_transaction(|| {
        let db = db.clone();
        let id = id.clone();
        let sequence = sequence.clone();
        let updates = updates.clone();
        let skipped = skipped.clone();
        async move {
            db.get_document("users", &id, Vec::new(), true).await?;
            db.delete_documents(
                "tokens",
                vec![
                    utopia_database::Query::equal("userInternalId", [sequence.as_str()]),
                    utopia_database::Query::equal("type", [TOKEN_TYPE_RECOVERY, TOKEN_TYPE_RECOVERY_OTP]),
                ],
                utopia_database::database::BATCH_SIZE,
                None,
            )
            .await?;
            let mut updated =
                db.skip_filters(Some(skipped.as_slice()), db.update_document("users", &id, updates)).await?;
            if updated.is_empty() {
                return Ok(updated);
            }
            for filter in [TARGETS, SESSIONS] {
                let value = filters::sub_query(&db, filter, &updated).await?;
                updated.put(sub_query_attribute(filter), value);
            }
            if invalidate {
                db.delete_documents(
                    "challenges",
                    vec![utopia_database::Query::equal("userInternalId", [sequence.as_str()])],
                    utopia_database::database::BATCH_SIZE,
                    None,
                )
                .await?;
                let user = User::from(&updated);
                let sessions: Vec<&str> = user.sessions.iter().map(|session| session.id.as_str()).collect();
                User::end_sessions(&db, &id, &sessions).await?;
            }
            Ok(updated)
        }
    })))
    .await?;
    if updated.is_empty() {
        return Err(Error::new(ErrorType::UserNotFound));
    }
    reported(db.purge_cached_document("users", &user.id)).await?;
    Ok(User::from(&updated))
}

/// `TOKEN_TYPE_RECOVERY`.
const TOKEN_TYPE_RECOVERY: i64 = 3;
/// `TOKEN_TYPE_RECOVERY_OTP`.
const TOKEN_TYPE_RECOVERY_OTP: i64 = 11;

/// The attribute a user sub-query filter fills (`subQueryTargets`:
/// `targets`).
fn sub_query_attribute(filter: &str) -> String {
    let name = filter.strip_prefix("subQuery").unwrap_or(filter);
    let mut chars = name.chars();
    chars.next().map(|first| first.to_ascii_lowercase().to_string() + chars.as_str()).unwrap_or_default()
}

/// Input of [`create_user`].
pub struct NewUser {
    pub hash: Box<dyn Hash>,
    pub user_id: String,
    pub email: Option<String>,
    pub password: Option<String>,
    pub phone: Option<String>,
    pub name: Option<String>,
    pub password_pwned: Option<bool>,
}

/// `Users\Base::createUser`.
pub async fn create_user(context: &mut ActionContext<'_>, input: NewUser) -> Result<User> {
    let db = context.db()?;
    let name = input.name.unwrap_or_default();
    let history_limit = context.project().auth_int("passwordHistory", 0);
    let email = input.email.filter(|e| !e.is_empty()).map(|e| e.to_lowercase());

    if let Some(email) = &email
        && identity_email_taken(&db, email, None).await?
    {
        return Err(Error::new(ErrorType::UserEmailAlreadyExists));
    }

    let user_id = id_or_unique(input.user_id);

    if context.project().auth_bool("personalDataCheck", false)
        && !appwrite_core::validators::personal_data_ok(
            input.password.as_deref(),
            &user_id,
            email.as_deref(),
            Some(&name),
            input.phone.as_deref(),
            true,
            // Hashed imports cannot be checked against the deny list.
            &if input.hash.name() == "plaintext" {
                context.project().auth_strings("personalDataDenyList")
            } else {
                Vec::new()
            },
        )
    {
        return Err(Error::new(ErrorType::UserPasswordPersonalData));
    }

    let meta = Metadata::of(email.as_deref());
    context.check_email_policy(&meta)?;

    let plaintext = input.hash.name() == "plaintext";
    let password = input.password.filter(|p| !p.is_empty());
    let (hashed, hash) = match &password {
        Some(p) if plaintext => {
            context.validate_password(p, None).await?;
            (Some(hash_password(p.clone()).await?), proof())
        }
        Some(p) => (Some(p.clone()), input.hash),
        None => (None, proof()),
    };

    let now = Value::from(Timestamp::now());
    let history: Vec<String> = match (&hashed, history_limit) {
        (Some(h), limit) if limit != 0 => vec![h.clone()],
        _ => Vec::new(),
    };
    let search = [Some(user_id.as_str()), email.as_deref(), input.phone.as_deref(), Some(name.as_str())]
        .map(|v| v.unwrap_or(""))
        .join(" ");
    let mut user = Document::default();
    user.put("$id", Value::from(user_id.as_str()));
    let any = Role::any();
    let owner = Role::user(&user_id, "");
    user.put(
        "$permissions",
        list(
            [Permission::read(&any), Permission::update(&owner), Permission::delete(&owner)]
                .map(|p| Value::from(p.as_str())),
        ),
    );
    user.put("email", text(email.as_deref()));
    user.put("emailVerification", Value::Bool(false));
    user.put("phone", text(input.phone.as_deref()));
    user.put("phoneVerification", Value::Bool(false));
    user.put("status", Value::Bool(true));
    user.put("labels", list([]));
    user.put("password", text(hashed.as_deref()));
    user.put("passwordHistory", documents::strings(&history));
    user.put("passwordUpdate", if hashed.is_some() { now.clone() } else { Value::Null });
    user.put("hash", hash.name().into());
    user.put("hashOptions", hash_options(hash.as_ref()));
    user.put("registration", now);
    user.put("reset", Value::Bool(false));
    user.put("name", name.as_str().into());
    user.put("prefs", Value::Object(Default::default()));
    user.put("sessions", Value::Null);
    user.put("tokens", Value::Null);
    user.put("memberships", Value::Null);
    user.put("search", search.as_str().into());
    meta.apply(&mut user);
    user.put("passwordPwned", input.password_pwned.map(Value::Bool).unwrap_or(Value::Null));

    // A new user has no sessions, targets, ... yet: its sub-queries would
    // find nothing (its targets are created below).
    let skipped = skipped(&[]);
    context.commit();
    let created = match db.skip_filters(Some(skipped.as_slice()), db.create_document("users", user)).await {
        Ok(created) => created,
        Err(e) if e.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserAlreadyExists)),
        Err(e) => return Err(e.into()),
    };
    // An edition that bounds the users of a project counts them now, and refuses the one past it.
    context.user_created(&db, &created).await?;
    let mut user = User::from(&created);

    if let Some(email) = &email
        && let Some(t) = create_target(&db, &user, "email", email).await?
    {
        user.targets.push(t);
    }
    if let Some(phone) = input.phone.as_deref().filter(|p| !p.is_empty())
        && let Some(t) = create_target(&db, &user, "sms", phone).await?
    {
        user.targets.push(t);
    }
    db.purge_cached_document("users", &user.id).await?;
    Ok(user)
}

/// `Deletes\Targets::delete`: the user's targets, each with its subscribers
/// (decrementing their topics' totals).
pub async fn delete_user_targets(db: &Database, user_sequence: &str) -> Result<()> {
    db.delete_documents(
        "targets",
        vec![Query::equal("userInternalId", [user_sequence.to_string()]), Query::order_asc("", None)],
        utopia_database::database::BATCH_SIZE,
        Some(&mut DeleteSubscribers { db }),
    )
    .await?;
    Ok(())
}

/// `Deletes\Targets::deleteSubscribers`, for each deleted target.
struct DeleteSubscribers<'a> {
    db: &'a Database,
}

#[async_trait]
impl Callback<Document> for DeleteSubscribers<'_> {
    async fn call(&mut self, target: Document) -> utopia_database::Result<()> {
        let mut topics = DecreaseTopic { db: self.db, provider_type: target.string_or_empty("providerType") };
        self.db
            .delete_documents(
                "subscribers",
                vec![
                    Query::equal("targetInternalId", [documents::query_value(target.sequence())]),
                    Query::order_asc("", None),
                ],
                utopia_database::database::BATCH_SIZE,
                Some(&mut topics),
            )
            .await?;
        Ok(())
    }
}

/// Decrements the subscriber total of a deleted subscriber's topic.
struct DecreaseTopic<'a> {
    db: &'a Database,
    provider_type: String,
}

#[async_trait]
impl Callback<Document> for DecreaseTopic<'_> {
    async fn call(&mut self, subscriber: Document) -> utopia_database::Result<()> {
        let db = self.db;
        let topic_id = subscriber.string_or_empty("topicId");
        let topic_internal_id = documents::query_value(subscriber.get("topicInternalId"));
        let skipped = filters::names(filters::TOPICS_SUBQUERIES);
        let topic = db
            .skip_filters(
                Some(skipped.as_slice()),
                db.find_one(
                    "topics",
                    vec![Query::select(["$id", "$sequence"]), Query::equal("$sequence", [topic_internal_id])],
                ),
            )
            .await?;
        if topic.is_empty() {
            return Ok(());
        }
        let total = match self.provider_type.as_str() {
            "email" => "emailTotal",
            "sms" => "smsTotal",
            "push" => "pushTotal",
            _ => return Err(utopia_database::Error::new(Kind::Exception, "Invalid target provider type")),
        };
        let decreased = db
            .skip_filters(
                Some(skipped.as_slice()),
                db.decrease_document_attribute("topics", &topic_id, total, Value::Int(1), Some(Value::Int(0))),
            )
            .await;
        match decreased {
            Err(e) if e.is_a(Kind::Limit) => {
                tracing::error!(topic = topic_id, error = %e, "Delete subscribers decreaseDocumentAttribute");
                Ok(())
            }
            other => other.map(|_| ()),
        }
    }
}

/// `Deletes\Identities::delete`: the user's identities.
pub async fn delete_user_identities(db: &Database, user_sequence: &str) -> Result<()> {
    db.delete_documents(
        "identities",
        vec![Query::equal("userInternalId", [user_sequence.to_string()]), Query::order_asc("", None)],
        utopia_database::database::BATCH_SIZE,
        None,
    )
    .await?;
    Ok(())
}
