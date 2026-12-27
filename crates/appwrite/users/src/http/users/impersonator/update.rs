//! `PATCH /v1/users/:userId/impersonator`: `Modules/Users/Http/Users/Impersonator/Update.php`.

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
    impersonator: param!("impersonator", RequiredBool(Boolean::LOOSE), "Whether the user can impersonate other users. When true, the user can browse project users to choose a target and can pass impersonation headers to act as that user. Internal audit logs still attribute impersonated actions to the original impersonator and store the target user details only in internal audit payload data."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/impersonator",
    name: "updateUserImpersonator",
    sdk: "updateImpersonator",
    scopes: WRITE,
    summary: "Update user impersonator capability",
    description: "Enable or disable whether a user can impersonate other users. When impersonation headers are used, the request runs as the target user for API behavior, while internal audit logs still attribute the action to the original impersonator and store the impersonated target details only in internal audit payload data. Account endpoints are read-only while impersonating: they report the target's account, and anything that would change it is refused, so an impersonator cannot alter the target's credentials or delete their account.\n",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.impersonator",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/impersonator`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update_one(context, &params.user_id, "impersonator", DbValue::Bool(params.impersonator)).await
}
