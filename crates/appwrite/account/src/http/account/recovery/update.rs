//! `PUT /v1/account/recovery`: `Modules/Account/Http/Account/Recovery/Update.php`.

use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::User;
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::recovery::{reset, reset_response};
use crate::http::inputs::NewPassword;
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone()];

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    secret: param!("secret", RequiredText(256), "Valid reset token."),
    password: param!("password", NewPassword, "New user password. Must be between 8 and 256 chars."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/recovery",
    name: "updateRecovery",
    sdk: "updateRecovery",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].recovery.[tokenId].update",
    audit: audit("recovery.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, log_refusals: true, ..Labels::NONE },
    dry_run: true,
    summary: "Update password recovery (confirmation)",
    description: "/docs/references/account/update-recovery.md",
    group: "recovery",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "token")],
    serve: Rust(action)
);

/// `PUT /v1/account/recovery`: the emailed link's secret sets a new password.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let secret = params.secret;
    let password = params.password;
    let db = context.db()?;
    let profile = db.get_document("users", &user_id, Vec::new(), false).await?;
    // An unknown user answers like a wrong secret, so the route can't tell which accounts exist.
    if profile.is_empty() {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    context.attempted(&User::from(&profile));
    let Some(verified) = crate::base::token_verify_of(&profile, Some(proofs::TOKEN_TYPE_RECOVERY), &secret) else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    let id = profile.id().to_owned();
    let token = reset(context, profile, verified, &password).await?;
    Ok(reset_response(context, &id, &token))
}
