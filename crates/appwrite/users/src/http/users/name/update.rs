//! `PATCH /v1/users/:userId/name`: `Modules/Users/Http/Users/Name/Update.php`.

use utopia_database::Value as DbValue;
use utopia_http::Response;

use appwrite_core::platform::params::{ClearableText, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::http::users::update_one;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    name: param!("name", ClearableText(128), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/name",
    name: "updateUserName",
    sdk: "updateName",
    scopes: WRITE,
    summary: "Update name",
    description: "Update the user name by its unique ID.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.name",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/name`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update_one(context, &params.user_id, "name", DbValue::from(params.name.as_str())).await
}
