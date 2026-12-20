//! `PATCH /v1/users/:userId/verification`: `Modules/Users/Http/Users/Verification/Update.php`.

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
    email_verification: param!("emailVerification", RequiredBool(Boolean::STRICT), "User email verification status."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/verification",
    name: "updateUserEmailVerification",
    sdk: "updateEmailVerification",
    scopes: WRITE,
    summary: "Update email verification",
    description: "Update the user email verification status by its unique ID.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.verification",
    audit: audit("verification.update", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/verification`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update_one(context, &params.user_id, "emailVerification", DbValue::Bool(params.email_verification)).await
}
