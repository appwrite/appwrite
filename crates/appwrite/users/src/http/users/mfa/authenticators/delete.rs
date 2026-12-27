//! `DELETE /v1/users/:userId/mfa/authenticators/:type`: `Modules/Users/Http/Users/MFA/Authenticators/Delete.php`.

use utopia_http::Response;
use utopia_validators::object::WhiteList;

use appwrite_core::params;
use appwrite_core::platform::params::{Input, Parameter, Uid};
use appwrite_core::platform::{ActionContext, Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    kind: param!("type", AuthenticatorType, "Type of authenticator."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/mfa/authenticators/:type",
    name: "deleteUserMFAAuthenticator",
    sdk: "deleteMFAAuthenticator",
    scopes: WRITE,
    summary: "Delete authenticator",
    description: "/docs/references/users/delete-mfa-authenticator.md",
    group: "mfa",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    sdk_aliases: &[("deleteMfaAuthenticator", "1.8.0")],
    event: "users.[userId].delete.mfa",
    audit: audit("user.update", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/:userId/mfa/authenticators/:type`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_for_change(&db, &params.user_id, &[base::AUTHENTICATORS]).await?;
    let Some(authenticator) =
        user.authenticators.iter().find(|a| a.kind.as_deref() == Some(params.kind.as_str())).cloned()
    else {
        return Err(Error::new(ErrorType::UserAuthenticatorNotFound));
    };
    // `TOTP::isLastFactor()`: MFA has to be disabled first, so the account never reports more
    // protection than it enforces.
    if user.mfa == Some(true)
        && authenticator.verified == Some(true)
        && user.email_verification != Some(true)
        && user.phone_verification != Some(true)
    {
        return Err(Error::new(ErrorType::UserAuthenticatorLastFactor));
    }
    context.commit();
    db.delete_document("authenticators", &authenticator.id).await?;
    db.purge_cached_document("users", &user.id).await?;
    context.event_param("userId", user.id.clone());
    Ok(context.no_content())
}

struct AuthenticatorType;
impl AuthenticatorType {
    const TYPES: &'static [&'static str] = &["totp"];
}
impl Input for AuthenticatorType {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::new(Self::TYPES))
    }
}
impl Parameter for AuthenticatorType {
    fn metadata(&self) -> serde_json::Value {
        serde_json::json!({"default": null, "validator": "WhiteList", "values": Self::TYPES, "enum": {"name": "AuthenticatorType"}})
    }
}
