//! `PATCH /v1/users/:userId/impersonator`: `Modules/Users/Http/Users/Impersonator/Update.php`.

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
    PATCH "/v1/users/:userId/impersonator",
    name: "updateUserImpersonator",
    sdk: "updateImpersonator",
    scopes: WRITE,
    event: "users.[userId].update.impersonator",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/impersonator`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let value = php::truthy(&context.required("impersonator", &Boolean::LOOSE)?);
    update_one(context, &user_id, "impersonator", DbValue::Bool(value)).await
}
