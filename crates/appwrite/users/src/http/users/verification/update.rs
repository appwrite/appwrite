//! `PATCH /v1/users/:userId/verification`: `Modules/Users/Http/Users/Verification/Update.php`.

use php_std::value as php;
use utopia_database::Value as DbValue;
use utopia_http::Response;
use utopia_validators::object::Boolean;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::http::users::update_one;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/verification",
    name: "updateUserEmailVerification",
    sdk: "updateEmailVerification",
    scopes: WRITE,
    event: "users.[userId].update.verification",
    audit: audit("verification.update", "user/{request.userId}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/verification`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let value = php::truthy(&context.required("emailVerification", &Boolean::STRICT)?);
    update_one(context, &user_id, "emailVerification", DbValue::Bool(value)).await
}
