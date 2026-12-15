//! `POST /v1/account/mfa/authenticators/:type`: `Modules/Account/Http/Account/MFA/Authenticators/Create.php`.

use serde_json::json;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::WhiteList;

use appwrite_core::auth::totp;
use appwrite_core::database::unique_id;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::MfaTypeModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::owner_permissions;
use crate::http::account::mfa::TOTP;
use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    POST "/v1/account/mfa/authenticators/:type",
    name: "createMFAAuthenticator",
    sdk: "createMfaAuthenticator",
    scopes: ACCOUNT,
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `POST /v1/account/mfa/authenticators/:type`: a new, unverified TOTP authenticator, its
/// secret and provisioning URI. An unverified one the account had is replaced.
pub async fn action(context: &mut Context) -> Result<Response> {
    let _type = context.required_str("type", &WhiteList::new(&[TOTP]))?;
    let Some(user) = context.user.clone() else {
        return Err(Error::internal("The request has no user"));
    };
    // `setLabel()` and `setIssuer()` refuse what otphp can't put in a provisioning URI.
    let Some(label) = user.email.clone() else {
        return Err(Error::internal("The account has no email to label the authenticator with"));
    };
    totp::validate_label(&label)?;
    let issuer = context.project.name.clone();
    totp::validate_issuer(&issuer)?;
    let secret = totp::generate_secret();

    let db = context.db()?;
    if let Some(existing) = user.authenticators.iter().find(|a| a.kind.as_deref() == Some(TOTP)) {
        if existing.verified == Some(true) {
            return Err(Error::new(ErrorType::UserAuthenticatorAlreadyVerified));
        }
        db.delete_document("authenticators", &existing.id).await?;
    }
    let uri = totp::provisioning_uri(&secret, &label, &issuer)?;

    let mut authenticator = Document::default();
    authenticator.put("$id", Value::from(unique_id().as_str()));
    authenticator.put("userId", Value::from(user.id.as_str()));
    authenticator.put("userInternalId", appwrite_core::database::documents::internal_id(user.sequence));
    authenticator.put("type", Value::from(TOTP));
    authenticator.put("verified", Value::Bool(false));
    authenticator.put("data", Value::from_json(&json!({ "secret": secret })));
    authenticator.put("$permissions", owner_permissions(&user.id));
    db.create_document("authenticators", authenticator).await?;
    db.purge_cached_document("users", &user.id).await?;

    let model = MfaTypeModel { secret: &secret, uri: &uri };
    context.event_param("userId", user.id.clone());
    context.event_payload_sensitive(&model, &["secret", "uri"]);
    Ok(context.ok(&model))
}
