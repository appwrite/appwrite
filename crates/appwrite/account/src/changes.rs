//! What the Account's address and password changes share: the current password check, the
//! policies a first password meets, and the email or phone change under the user row lock
//! (`Email/Update.php`, `Phone/Update.php`, `Password/Update.php`).

use serde_json::{Value as Json, json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Query, Value};
use utopia_validators::object::Validator;

use appwrite_core::auth::proofs;
use appwrite_core::crypto;
use appwrite_core::database::documents::{self, Attributes, User};
use appwrite_core::database::filters;
use appwrite_core::platform::ActionContext;
use appwrite_core::validators::{PasswordDictionary, PasswordStrength, personal_data_ok};
use appwrite_core::{Error, ErrorType, Result};

/// `TOKEN_TYPE_RECOVERY`, `TOKEN_TYPE_RECOVERY_OTP`.
pub(crate) const RECOVERY_TOKENS: [i64; 2] = [3, 11];

/// `ProofsPassword::createHash($user->hash, $user->hashOptions)->verify($password, $user->password)`.
/// Fails when the check itself does.
pub(crate) async fn verifies(user: &User, password: &str) -> Result<bool> {
    let proof = proofs::proof();
    let kind = user.hash.clone().unwrap_or_else(|| proof.name().to_owned());
    let options = user
        .hash_options
        .clone()
        .unwrap_or_else(|| proofs::hash_options(proof.as_ref()).try_to_json().unwrap_or(json!({})));
    let stored = user.password.clone().unwrap_or_default();
    let verified = proofs::check_password(kind, options, password.to_owned(), stored).await?;
    verified.ok_or_else(unchecked)
}

/// The answer for a stored password that cannot be checked.
pub(crate) fn unchecked() -> Error {
    Error::internal("The stored password cannot be checked.")
}

/// The answer for a user with a password date whose password was not read: PHP fails on one that
/// is missing or not encrypted, and refuses one that does not decrypt. The stored text, read once
/// more without its filters, tells them apart; the password is not checked again.
pub(crate) async fn unread(db: &Database, id: &str) -> Result<Error> {
    let find = db.find_one("users", vec![Query::equal("$id", [id])]);
    let user = db.authorization().skip(db.skip_filters(None::<&[&str]>, find)).await?;
    let encrypted = user.string("password").as_deref().and_then(crypto::fields);
    Ok(if encrypted.is_some() { Error::new(ErrorType::UserInvalidCredentials) } else { unchecked() })
}

/// `!empty($user->getAttribute('passwordUpdate'))`: the account has set a password.
pub(crate) fn has_password(user: &User) -> bool {
    user.password_update.is_some()
}

/// `LockedUser::lockUser()`: locks the user's row in the transaction that changes their
/// credentials, and checks again what the request was let in on. Hashing a password takes long
/// enough for the account to be blocked, or its password to be reset, since. `verified` is the
/// stored password `password` was checked against, empty when the user had none.
///
/// The inner error refuses the request (`USER_NOT_FOUND`, `USER_BLOCKED`,
/// `USER_INVALID_CREDENTIALS`).
pub(crate) async fn lock_user(
    db: &Database,
    id: &str,
    password: &str,
    verified: &str,
) -> utopia_database::Result<Result<User>> {
    let current = db.authorization().skip(db.get_document("users", id, Vec::new(), true)).await?;
    if current.is_empty() {
        return Ok(Err(Error::new(ErrorType::UserNotFound)));
    }
    let current = User::from(&current);
    if current.status == Some(false) {
        return Ok(Err(Error::new(ErrorType::UserBlocked)));
    }
    // A sign-in can store the same password under a newer hash, so a changed one is checked
    // rather than refused.
    let stored = current.password.as_deref().unwrap_or_default();
    if stored != verified {
        let matches = match stored.is_empty() {
            true => Ok(false),
            false => verifies(&current, password).await,
        };
        match matches {
            Ok(true) => {}
            Ok(false) => return Ok(Err(Error::new(ErrorType::UserInvalidCredentials))),
            Err(e) => return Ok(Err(e)),
        }
    }
    Ok(Ok(current))
}

/// The current password, checked only when the account has one (`USER_INVALID_CREDENTIALS`).
pub(crate) async fn check_current(context: &mut ActionContext<'_>, user: &User, password: &str) -> Result<()> {
    if has_password(user) && user.password.is_none() {
        return Err(unread(&context.db()?, &user.id).await?);
    }
    if has_password(user) && !verifies(user, password).await? {
        return Err(Error::new(ErrorType::UserInvalidCredentials));
    }
    Ok(())
}

/// The policies account creation applies, for an account's first password (an anonymous
/// account that adds an address): strength, dictionary, personal data and pwned. Returns
/// `passwordPwned`, `None` when the policy did not look.
pub(crate) async fn first_password_policies(
    context: &ActionContext<'_>,
    user: &User,
    password: &str,
    email: Option<&str>,
    phone: Option<&str>,
) -> Result<Option<bool>> {
    let project = context.project();
    let value = Json::String(password.to_owned());
    let strength = PasswordStrength::from_policy(project.auth("passwordStrength"), false);
    if !strength.is_valid(&value) {
        return Err(invalid_password(&strength.description()));
    }
    let dictionary = PasswordDictionary {
        dictionary: context.password_dictionary(),
        enabled: project.auth_bool("passwordDictionary", false),
        allow_empty: false,
        deny_list: project.auth_strings("passwordDictionaryDenyList"),
    };
    if !dictionary.is_valid(&value) {
        return Err(invalid_password(&dictionary.description()));
    }
    if project.auth_bool("personalDataCheck", false)
        && !personal_data_ok(
            Some(password),
            &user.id,
            email,
            user.name.as_deref(),
            phone,
            false,
            &project.auth_strings("personalDataDenyList"),
        )
    {
        return Err(Error::new(ErrorType::UserPasswordPersonalData));
    }
    pwned(context, password).await
}

/// `passwordPwned` as the project's policy decides it: `None` when the policy is off, and
/// `USER_PASSWORD_PWNED` when the policy refuses pwned passwords.
pub(crate) async fn pwned(context: &ActionContext<'_>, password: &str) -> Result<Option<bool>> {
    let policy = context.project().auth("passwordPwned").cloned().unwrap_or(Json::Null);
    let pwned = match policy.get("enabled").map(php_std::value::truthy).unwrap_or(true) {
        true => Some(context.is_pwned(password).await?),
        false => None,
    };
    if pwned == Some(true) && policy.get("users").map(php_std::value::truthy).unwrap_or(false) {
        return Err(Error::new(ErrorType::UserPasswordPwned));
    }
    Ok(pwned)
}

fn invalid_password(description: &str) -> Error {
    Error::with_message(ErrorType::GeneralArgumentInvalid, format!("Invalid `password` param: {description}"))
}

/// The attributes of a first password: its hash, history, pwned flag and algorithm.
pub(crate) async fn first_password(
    context: &ActionContext<'_>,
    updates: &mut Document,
    password: &str,
    pwned: Option<bool>,
) -> Result<()> {
    let hash = proofs::hash_password(password.to_owned()).await?;
    let proof = proofs::proof();
    let history = context.project().auth_int("passwordHistory", 0);
    updates.put("password", Value::from(hash.as_str()));
    updates.put("passwordHistory", documents::strings(&if history > 0 { vec![hash.clone()] } else { Vec::new() }));
    updates.put("passwordPwned", pwned.map(Value::Bool).unwrap_or(Value::Null));
    updates.put("hash", Value::from(proof.name()));
    updates.put("hashOptions", proofs::hash_options(proof.as_ref()));
    updates.put("passwordUpdate", Timestamp::now().into());
    updates.put("reset", Value::Bool(false));
    Ok(())
}

/// `channel` (`email` or `phone`) moves to `address` with `updates`, under the user row lock:
/// the target of the address the locked row held follows it, the proofs bound to the old
/// address are voided when it changed, and a first password voids the recovery tokens.
/// The inner error is [`lock_user`]'s. A unique index refusing the address is the database's
/// `Duplicate`.
pub(crate) async fn change_address(
    db: &Database,
    user: &User,
    password: &str,
    channel: &'static str,
    address: &str,
    updates: Document,
    first_password: bool,
) -> utopia_database::Result<Result<User>> {
    let unchecked = db.authorization();
    let changed = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let unchecked = unchecked.clone();
        let id = user.id.clone();
        let updates = updates.clone();
        let address = address.to_owned();
        let password = password.to_owned();
        let verified = user.password.clone().unwrap_or_default();
        Box::pin(async move {
            let current = match lock_user(&db, &id, &password, &verified).await? {
                Ok(current) => current,
                Err(refused) => return Ok(Err(refused)),
            };
            let locked = match channel {
                "email" => current.email,
                _ => current.phone,
            };
            let mut updated = db.update_document("users", &id, updates).await?;
            let targets = filters::sub_query(&db, "subQueryTargets", &updated).await?;
            updated.put("targets", targets);
            let mut user = User::from(&updated);
            if let Some(target) = locked.as_deref().and_then(|l| user.targets.iter_mut().find(|t| t.identifier == l)) {
                let mut moved = Document::default();
                moved.put("identifier", Value::from(address.as_str()));
                unchecked.skip(db.update_document("targets", &target.id, moved)).await?;
                target.identifier = address.clone();
            }
            if locked.as_deref() != Some(address.as_str()) {
                unchecked.skip(User::void_address_proofs(&db, &user.sequence, channel)).await?;
            }
            if first_password {
                unchecked.skip(delete_recovery_tokens(&db, &user.sequence)).await?;
            }
            Ok(Ok(user))
        })
    }))
    .await?;
    if let Ok(user) = &changed {
        db.purge_cached_document("users", &user.id).await?;
    }
    Ok(changed)
}

/// `User::deleteRecoveryTokens`: the account's pending recovery links and codes.
pub(crate) async fn delete_recovery_tokens(db: &Database, sequence: &str) -> utopia_database::Result<()> {
    if sequence.is_empty() {
        return Ok(());
    }
    db.delete_documents(
        "tokens",
        vec![Query::equal("userInternalId", [sequence.to_string()]), Query::equal("type", RECOVERY_TOKENS)],
        utopia_database::database::BATCH_SIZE,
        None,
    )
    .await?;
    Ok(())
}

/// `User::invalidateAuthentication`: every MFA challenge, and every session but `keep`, in the
/// caller's transaction.
pub(crate) async fn invalidate_authentication(
    db: &Database,
    user: &User,
    keep: Option<&str>,
) -> utopia_database::Result<()> {
    if !user.sequence.is_empty() {
        db.delete_documents(
            "challenges",
            vec![Query::equal("userInternalId", [user.sequence.to_string()])],
            utopia_database::database::BATCH_SIZE,
            None,
        )
        .await?;
    }
    let sessions: Vec<&str> = user.sessions.iter().map(|s| s.id.as_str()).filter(|id| Some(*id) != keep).collect();
    User::end_sessions(db, &user.id, &sessions).await
}
