//! `PATCH /v1/users/:userId/name`: `Modules/Users/Http/Users/Name/Update.php`.

use utopia_database::Value as DbValue;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::http::users::update_one;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/name",
    name: "updateUserName",
    sdk: "updateName",
    scopes: WRITE,
    event: "users.[userId].update.name",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/name`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let name = context.required_str("name", &Text::with_min(128, 0))?;
    update_one(context, &user_id, "name", DbValue::from(name.as_str())).await
}
