//! `POST /v1/account/mfa/authenticators/:type`: `Modules/Account/Http/Account/MFA/Authenticators/Create.php`.

use serde_json::json;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::totp;
use appwrite_core::database::unique_id;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaTypeModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::owner_permissions;
use crate::http::account::mfa::TOTP;
use crate::http::inputs::AuthenticatorType;
use crate::{ACCOUNT, audit};

params! { Params {
    kind: param!("type", AuthenticatorType, "Type of authenticator. Must be `totp`"),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/mfa/authenticators/:type",
    name: "createMFAAuthenticator",
    sdk: "createMfaAuthenticator",
    scopes: ACCOUNT,
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Create authenticator",
    description: "/docs/references/account/create-mfa-authenticator.md",
    group: "mfa",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "mfaType")],
    sdk_current: "createMFAAuthenticator",
    sdk_aliases: &[("createMfaAuthenticator", "1.8.0")],
    serve: Rust(action)
);

/// `POST /v1/account/mfa/authenticators/:type`: a new, unverified TOTP authenticator, its
/// secret and provisioning URI. An unverified one the account had is replaced.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let _type = params.kind;
    let Some(user) = context.user().cloned() else {
        return Err(Error::internal("The request has no user"));
    };
    // `setLabel()` and `setIssuer()` refuse what otphp can't put in a provisioning URI.
    let Some(label) = user.email.clone() else {
        return Err(Error::internal("The account has no email to label the authenticator with"));
    };
    totp::validate_label(&label)?;
    let issuer = context.project().name.clone();
    totp::validate_issuer(&issuer)?;
    let secret = totp::generate_secret();

    let db = context.db()?;
    if let Some(existing) = user.authenticators.iter().find(|a| a.kind.as_deref() == Some(TOTP)) {
        if existing.verified == Some(true) {
            return Err(Error::new(ErrorType::UserAuthenticatorAlreadyVerified));
        }
        context.commit();
        db.delete_document("authenticators", &existing.id).await?;
    }
    let uri = totp::provisioning_uri(&secret, &label, &issuer)?;

    let mut authenticator = Document::default();
    authenticator.put("$id", Value::from(unique_id().as_str()));
    authenticator.put("userId", Value::from(user.id.as_str()));
    authenticator.put("userInternalId", appwrite_core::database::documents::internal_id(&user.sequence));
    authenticator.put("type", Value::from(TOTP));
    authenticator.put("verified", Value::Bool(false));
    authenticator.put("data", Value::from_json(&json!({ "secret": secret })));
    authenticator.put("$permissions", owner_permissions(&user.id));
    context.commit();
    db.create_document("authenticators", authenticator).await?;
    db.purge_cached_document("users", &user.id).await?;

    let model = MfaTypeModel { secret: &secret, uri: &uri };
    context.event_param("userId", user.id.clone());
    context.event_payload_sensitive(&model, &["secret", "uri"]);
    Ok(context.ok(&model))
}
