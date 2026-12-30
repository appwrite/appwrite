//! `PUT /v1/account/passkeys/:passkeyId/verification`: `Modules/Account/Http/Account/Passkeys/Verification/Update.php`.

use serde_json::json;
use utopia_database::{Document, Kind, Value};
use utopia_http::Response;

use appwrite_core::database::documents::Authenticator;
use appwrite_core::params;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::inputs::Credential;
use crate::passkeys::{self, REGISTRATION};
use crate::{ACCOUNT, GROUPS_RECENT_SESSION, audit};

params! { Params {
    passkey_id: param!("passkeyId", ProjectUid, "Passkey ID."),
    credential: param!("credential", Credential, "Registration credential returned by the authenticator, in the JSON form produced by `PublicKeyCredential.toJSON()`."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

pub const ROUTE: Route = route!(
    PUT "/v1/account/passkeys/:passkeyId/verification",
    name: "updatePasskeyVerification",
    sdk: "updatePasskeyVerification",
    scopes: ACCOUNT,
    audit: audit("passkey.create", "user/{user.$id}"),
    groups: GROUPS_RECENT_SESSION,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Update passkey verification",
    description: "Complete a passkey registration started with [Create passkey](/docs/references/cloud/client-web/account#createPasskey). Pass the JSON form of the credential returned by `navigator.credentials.create()`, for example `credential.toJSON()`. Each registration can be verified once; a failed attempt requires starting it again.",
    group: "passkeys",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "passkey")],
    serve: Rust(action)
);

/// `PUT /v1/account/passkeys/:passkeyId/verification`: the credential completes the pending
/// passkey, in the session that started it. The challenge is spent whether it verifies or not.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let passkey_id = params.passkey_id;
    let not_found = || Error::new(ErrorType::UserPasskeyNotFound);
    // PHP's action takes a `Document $session`: without one it fails, before anything is spent.
    let (Some(user), Some(session_id)) = (context.user().cloned(), context.session().map(|session| session.id.clone()))
    else {
        return Err(Error::internal("The request has no session"));
    };
    // A changed configuration voids the challenges still open.
    let ceremony = passkeys::ceremony(context).ok_or_else(|| Error::new(ErrorType::UserInvalidToken))?;
    let db = context.db()?;
    let passkey = db.get_document("authenticators", &passkey_id, Vec::new(), false).await?;
    if !passkeys::pending(&passkey, &user) {
        return Err(not_found());
    }
    let challenge_id = passkeys::challenge_id(&passkey);
    let binding = json!({"passkeyId": passkey_id, "sessionId": session_id});
    let state = passkeys::consume(context, &challenge_id, REGISTRATION, &ceremony, Some(&user), binding).await?;
    let verified = ceremony
        .verify_registration(state.as_bytes(), &passkeys::array(&params.credential))
        .map_err(passkeys::failed)?;

    let mut updates = Document::default();
    updates.put("verified", Value::Bool(true));
    updates.put("identifier", Value::from(verified.identifier.as_str()));
    updates.put("algorithm", Value::Int(verified.algorithm().map_err(passkeys::failed)?));
    let record = php_std::Value::<php_std::Never>::Array(verified.record).to_json();
    updates.put("data", Value::from_json(&json!({"record": record})));
    // Locked, so a registration started again cannot replace the passkey while it is verified.
    let stored = Box::pin(db.with_transaction(|| {
        let (db, user, updates) = (db.clone(), user.clone(), updates.clone());
        let (passkey_id, challenge_id) = (passkey_id.clone(), challenge_id.clone());
        async move {
            let current = db.get_document("authenticators", &passkey_id, Vec::new(), true).await?;
            if !passkeys::pending(&current, &user) || passkeys::challenge_id(&current) != challenge_id {
                return Ok(None);
            }
            db.update_document("authenticators", &passkey_id, updates).await.map(Some)
        }
    }))
    .await;
    let stored = match stored {
        Ok(stored) => stored.ok_or_else(not_found)?,
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserPasskeyAlreadyExists)),
        Err(error) => return Err(error.into()),
    };
    db.purge_cached_document("users", &user.id).await?;
    Ok(context.ok(&PasskeyModel { passkey: &Authenticator::from(&stored) }))
}
