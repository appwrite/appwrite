//! `PATCH /v1/users/:userId/verification/phone`: `Modules/Users/Http/Users/Verification/Phone/Update.php`.

use utopia_database::Value as DbValue;
use utopia_http::Response;
use utopia_validators::object::Boolean;

use appwrite_core::platform::params::{RequiredBool, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::http::users::update_one;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    phone_verification: param!("phoneVerification", RequiredBool(Boolean::STRICT), "User phone verification status."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/verification/phone",
    name: "updateUserPhoneVerification",
    sdk: "updatePhoneVerification",
    scopes: WRITE,
    summary: "Update phone verification",
    description: "Update the user phone verification status by its unique ID.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.verification",
    audit: audit("verification.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/verification/phone`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update_one(context, &params.user_id, "phoneVerification", DbValue::Bool(params.phone_verification)).await
}
