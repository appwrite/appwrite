//! `PUT /v1/users/:userId/labels`: `Modules/Users/Http/Users/Labels/Update.php`.

use utopia_http::Response;

use appwrite_core::database::documents;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use super::UserLabels;
use crate::http::users::update_one;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    labels: param!("labels", UserLabels, "Array of user labels. Replaces the previous labels. Maximum of 1000 labels are allowed, each up to 36 alphanumeric characters long."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/users/:userId/labels",
    name: "updateUserLabels",
    sdk: "updateLabels",
    scopes: WRITE,
    summary: "Update user labels",
    description: "Update the user labels by its unique ID. \n\nLabels can be used to grant access to resources. While teams are a way for user's to share access to a resource, labels can be defined by the developer to grant access without an invitation. See the [Permissions docs](https://appwrite.io/docs/permissions) for more info.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.labels",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PUT /v1/users/:userId/labels`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update_one(context, &params.user_id, "labels", documents::strings(&params.labels)).await
}
