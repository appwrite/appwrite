//! `PATCH /v1/users/:userId/mfa`: `Modules/Users/Http/Users/MFA/Update.php`.

use utopia_database::Value as DbValue;
use utopia_http::Response;
use utopia_validators::object::Boolean;

use appwrite_core::Result;
use appwrite_core::platform::params::{Input, Parameter, Uid};
use appwrite_core::platform::{ActionContext, Context, Route};
use appwrite_core::response::UserModel;
use appwrite_core::{ok, params};

use crate::http::users::update_attribute;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    mfa: param!("mfa", MfaEnabled(Boolean::STRICT), "Enable or disable MFA."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/mfa",
    name: "updateUserMFA",
    sdk: "updateMFA",
    scopes: WRITE,
    summary: "Update MFA",
    description: "/docs/references/users/update-user-mfa.md",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    sdk_aliases: &[("updateMfa", "1.8.0")],
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/mfa`. The user's MQTT connections are revoked: a session left
/// short of factors no longer authorizes them.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user = update_attribute(context, &params.user_id, "mfa", DbValue::Bool(params.mfa)).await?;
    context.mqtt_revoke(&user.id).await;
    Ok(context.ok(&UserModel { user: &user, render: context.render() }))
}

struct MfaEnabled(Boolean);
impl Input for MfaEnabled {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        appwrite_core::platform::params::RequiredBool(self.0).read(context, name)
    }
}
impl Parameter for MfaEnabled {
    fn metadata(&self) -> serde_json::Value {
        serde_json::json!({"default": null, "validator": "Boolean", "loose": self.0.loose})
    }
}
