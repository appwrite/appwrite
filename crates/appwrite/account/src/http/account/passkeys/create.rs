//! `POST /v1/account/passkeys`: `Modules/Account/Http/Account/Passkeys/Create.php`.

use serde_json::json;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Kind, PermissionType, Query, Value};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Attributes, User};
use appwrite_core::database::unique_id;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};
use utopia_auth::passkeys::TIMEOUT;

use crate::base::{PROVIDER_PASSKEY, owner_permissions};
use crate::http::inputs::{EmptyText, PasskeyId};
use crate::passkeys::{self, REGISTRATION, USER_PASSKEYS};
use crate::{ACCOUNT, GROUPS_AUTH_RECENT_SESSION};

params! { Params {
    passkey_id: param!("passkeyId", PasskeyId, "Passkey ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", EmptyText(128), "Passkey name, shown when listing passkeys. Max length: 128 chars."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/passkeys",
    name: "createPasskey",
    sdk: "createPasskey",
    scopes: ACCOUNT,
    groups: GROUPS_AUTH_RECENT_SESSION,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Passkey), ..Labels::NONE },
    dry_run: true,
    summary: "Create passkey",
    description: "Start registering a passkey for the currently logged in user. The session must have signed in or completed an MFA challenge within the last 10 minutes. Pass the returned `publicKey` options to `navigator.credentials.create()`, then complete the registration with [Update passkey verification](/docs/references/cloud/client-web/account#updatePasskeyVerification). The passkey stays pending until verified, and the challenge expires after 5 minutes.",
    group: "passkeys",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "passkeyChallenge")],
    serve: Rust(action)
);

/// `APP_LIMIT_SUBQUERY`.
const READ_LIMIT: i64 = 1000;

/// `POST /v1/account/passkeys`: a pending passkey of the caller's and the challenge that verifies
/// it. Starting again with the same ID replaces the pending passkey.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    // PHP's action takes a `Document $session`: without one it fails, before anything is stored.
    let (Some(user), Some(session_id)) = (context.user().cloned(), context.session().map(|session| session.id.clone()))
    else {
        return Err(Error::internal("The request has no session"));
    };
    let ceremony = passkeys::start(context)?;
    // Shown by the authenticator when picking a passkey. Passkey-only accounts have no email or phone.
    let set = |value: &Option<String>| value.clone().filter(|value| !value.is_empty() && value != "0");
    let name = set(&user.name);
    let user_name =
        set(&user.email).or_else(|| set(&user.phone)).or_else(|| name.clone()).unwrap_or_else(|| user.id.clone());
    let passkey_id = if params.passkey_id == "unique()" { unique_id() } else { params.passkey_id };

    let db = context.db()?;
    context.commit();
    // The row lock keeps a verification that lands first from being deleted.
    Box::pin(db.with_transaction(|| {
        let (db, user, passkey_id) = (db.clone(), user.clone(), passkey_id.clone());
        async move {
            let existing = db.get_document("authenticators", &passkey_id, Vec::new(), true).await?;
            if passkeys::pending(&existing, &user) {
                db.delete_document("authenticators", &passkey_id).await?;
            }
            Ok(())
        }
    }))
    .await?;

    let registered = registered(&db, &user).await?;
    if registered.len() >= USER_PASSKEYS {
        return Err(Error::new(ErrorType::UserPasskeyLimitExceeded));
    }
    // The records keep one user handle per user and exclude authenticators already registered.
    let records: Vec<php_std::Array> = registered
        .iter()
        .filter(|passkey| passkey.boolean("verified") == Some(true))
        .map(|passkey| passkeys::array(&passkeys::record(passkey)))
        .collect();
    let display_name = name.as_ref().unwrap_or(&user_name);
    let challenge = ceremony
        .register(user_name.as_bytes(), display_name.as_bytes(), &records)
        .map_err(|error| Error::internal(error.to_string()))?;

    // The pending passkey points to its challenge, so a replaced registration's is never used.
    let challenge_id = unique_id();
    let mut passkey = Document::default();
    passkey.put("$id", Value::from(passkey_id.as_str()));
    passkey.put("$permissions", owner_permissions(&user.id));
    passkey.put("userId", Value::from(user.id.as_str()));
    passkey.put("userInternalId", documents::internal_id(&user.sequence));
    passkey.put("type", Value::from(PROVIDER_PASSKEY));
    passkey.put("verified", Value::Bool(false));
    passkey.put("name", Value::from(params.name.as_str()));
    passkey.put("data", Value::from_json(&json!({"challengeId": challenge_id})));
    match db.create_document("authenticators", passkey).await {
        Ok(_) => {}
        Err(error) if error.is_a(Kind::Duplicate) => {
            return Err(Error::with_message(
                ErrorType::UserPasskeyAlreadyExists,
                "A passkey with the requested ID already exists.",
            ));
        }
        Err(error) => return Err(error.into()),
    }
    // Counted again after the write, so concurrent registrations cannot pass the limit.
    if self::registered(&db, &user).await?.len() > USER_PASSKEYS {
        db.delete_document("authenticators", &passkey_id).await?;
        return Err(Error::new(ErrorType::UserPasskeyLimitExceeded));
    }

    let binding = json!({"passkeyId": passkey_id, "sessionId": session_id});
    let stored =
        passkeys::issue(context, &challenge_id, REGISTRATION, &ceremony, &challenge, Some(&user), binding).await?;
    db.purge_cached_document("users", &user.id).await?;
    Ok(passkeys::respond(context, &stored, &passkey_id, challenge))
}

/// `getPasskeys()`: the verified passkeys of `user` and the pending ones that can still be
/// verified. Abandoned registrations are deleted, so they stop counting towards the limit.
async fn registered(db: &Database, user: &User) -> Result<Vec<Document>> {
    let queries = vec![
        Query::equal("userInternalId", [user.sequence.as_str()]),
        Query::equal("type", [PROVIDER_PASSKEY]),
        Query::limit(READ_LIMIT),
    ];
    let abandoned = Timestamp::now().add_seconds(-TIMEOUT);
    let mut registered = Vec::new();
    for passkey in db.find("authenticators", queries, PermissionType::Read).await? {
        if passkey.boolean("verified") == Some(true) || passkey.datetime("$createdAt").is_some_and(|at| at >= abandoned)
        {
            registered.push(passkey);
        } else {
            db.delete_document("authenticators", passkey.id()).await?;
        }
    }
    Ok(registered)
}
