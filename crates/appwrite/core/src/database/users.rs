//! What the Users and Account actions share when they create or change a
//! user: its email metadata and the project's email policies, the owner's
//! permissions and its messaging targets.

use utopia_database::value::list;
use utopia_database::{Database, Document, Kind, Permission, Query, Role, Value};
use utopia_emails::Address;

use crate::database::documents::{self, Target, User, text};
use crate::platform::Context;
use crate::{Error, ErrorType, Result};

/// Email metadata stored on users (`emailCanonical`, `emailIs*`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Metadata {
    pub canonical: Option<String>,
    pub is_canonical: Option<bool>,
    pub is_corporate: Option<bool>,
    pub is_disposable: Option<bool>,
    pub is_free: Option<bool>,
}

impl Metadata {
    /// Computes the metadata the way `Users\Base::createUser` does: all
    /// `None` when the address cannot be parsed or has no canonical form.
    pub fn of(email: Option<&str>) -> Self {
        Self::parse(email.unwrap_or("")).unwrap_or_default()
    }

    /// `new Email($email)` and its canonical form, as the Account actions
    /// read it: `None` where PHP throws (`GENERAL_INVALID_EMAIL`).
    pub fn parse(email: &str) -> Option<Self> {
        let parsed = Address::new(email).ok()?;
        let canonical = parsed.canonical().ok()?.address();
        Some(Self {
            is_canonical: Some(parsed.get() == canonical.as_slice()),
            canonical: Some(String::from_utf8_lossy(&canonical).into_owned()),
            is_corporate: Some(parsed.is_corporate()),
            is_disposable: Some(parsed.is_disposable()),
            is_free: Some(parsed.is_free()),
        })
    }

    /// Sets the `emailCanonical` and `emailIs*` attributes.
    pub fn apply(&self, document: &mut Document) {
        let flag = |b: Option<bool>| b.map(Value::Bool).unwrap_or(Value::Null);
        document.put("emailCanonical", text(self.canonical.as_deref()));
        document.put("emailIsCanonical", flag(self.is_canonical));
        document.put("emailIsCorporate", flag(self.is_corporate));
        document.put("emailIsDisposable", flag(self.is_disposable));
        document.put("emailIsFree", flag(self.is_free));
    }
}

/// Email policy gates (`disposable`, `canonical`, `free`, `corporate`), each
/// where the plan supports it.
pub fn check_email_policy(context: &Context, meta: &Metadata) -> Result<()> {
    let project = &context.project;
    if context.plan_allows("supportsDisposableEmailValidation")
        && project.auth_bool("disposableEmails", false)
        && meta.is_disposable == Some(true)
    {
        return Err(Error::new(ErrorType::UserEmailDisposable));
    }
    if context.plan_allows("supportsCanonicalEmailValidation")
        && project.auth_bool("canonicalEmails", false)
        && !meta.is_canonical.unwrap_or(true)
    {
        return Err(Error::new(ErrorType::UserEmailNotCanonical));
    }
    if context.plan_allows("supportsFreeEmailValidation")
        && project.auth_bool("freeEmails", false)
        && meta.is_free == Some(true)
    {
        return Err(Error::new(ErrorType::UserEmailFree));
    }
    if context.plan_allows("supportsCorporateEmailValidation")
        && project.auth_bool("corporateEmails", false)
        && !meta.is_corporate.unwrap_or(true)
    {
        return Err(Error::new(ErrorType::UserEmailNotCorporate));
    }
    Ok(())
}

/// `read`, `update` and `delete` for the user (`Role::user($userId)`).
pub fn owner_permissions(user_id: &str) -> Value {
    let role = Role::user(user_id, "");
    list(
        [Permission::read(&role), Permission::update(&role), Permission::delete(&role)]
            .map(|p| Value::from(p.as_str())),
    )
}

/// A new user's permissions: anyone reads it, the user updates and deletes it.
pub fn user_permissions(user_id: &str) -> Value {
    let owner = Role::user(user_id, "");
    list(
        [Permission::read(&Role::any()), Permission::update(&owner), Permission::delete(&owner)]
            .map(|p| Value::from(p.as_str())),
    )
}

/// The target document `createUser` and the email/phone updates create.
pub fn new_target(user: &User, provider_type: &str, identifier: &str) -> Document {
    let mut target = Document::default();
    target.put("$permissions", owner_permissions(&user.id));
    target.put("userId", user.id.as_str().into());
    target.put("userInternalId", documents::internal_id(&user.sequence));
    target.put("providerType", provider_type.into());
    target.put("identifier", identifier.into());
    target
}

/// Creates a messaging target; on a duplicate identifier returns the
/// existing target (PHP appends it without raising).
pub async fn create_target(
    db: &Database,
    user: &User,
    provider_type: &str,
    identifier: &str,
) -> Result<Option<Target>> {
    match db.create_document("targets", new_target(user, provider_type, identifier)).await {
        Ok(target) => Ok(Some(Target::from(&target))),
        Err(e) if e.is_a(Kind::Duplicate) => target_by_identifier(db, identifier, None).await,
        Err(e) => Err(e.into()),
    }
}

/// `findOne('targets', [equal('identifier', [$identifier])])` (of another user
/// than `exclude_user_sequence`, when given).
pub async fn target_by_identifier(
    db: &Database,
    identifier: &str,
    exclude_user_sequence: Option<&str>,
) -> Result<Option<Target>> {
    let mut queries = vec![Query::equal("identifier", [identifier])];
    if let Some(sequence) = exclude_user_sequence {
        queries.push(Query::not_equal("userInternalId", sequence.to_string()));
    }
    let target = db.find_one("targets", queries).await?;
    Ok(if target.is_empty() { None } else { Some(Target::from(&target)) })
}

/// Whether an identity has `providerEmail = $email` (of another user than
/// `exclude_user_sequence`, when given).
pub async fn identity_email_taken(db: &Database, email: &str, exclude_user_sequence: Option<&str>) -> Result<bool> {
    let mut queries = vec![Query::equal("providerEmail", [email])];
    if let Some(sequence) = exclude_user_sequence {
        queries.push(Query::not_equal("userInternalId", sequence.to_string()));
    }
    Ok(!db.find_one("identities", queries).await?.is_empty())
}

/// `auths.limit`: refuses a new user once the project holds that many
/// (`USER_COUNT_EXCEEDED`, the console's own error on the console).
pub async fn check_user_limit(context: &mut Context, console_error: bool) -> Result<()> {
    let limit = context.project.auth_int("limit", 0);
    if limit == 0 {
        return Ok(());
    }
    let db = context.db()?;
    // `APP_LIMIT_USERS`.
    let total = db.count("users", Vec::new(), Some(10_000)).await?;
    if total >= limit {
        if console_error && context.project.is_console() {
            return Err(Error::new(ErrorType::UserConsoleCountExceeded));
        }
        return Err(Error::new(ErrorType::UserCountExceeded));
    }
    Ok(())
}
