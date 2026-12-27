//! `GET /v1/users/:userId`: `Modules/Users/Http/Users/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::UserModel;
use appwrite_core::{ok, params};

use crate::READ;
use crate::base;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId",
    name: "getUser",
    sdk: "get",
    scopes: READ,
    summary: "Get user",
    description: "Get a user by its unique ID.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    Ok(context.ok(&UserModel { user: &user, render: context.render() }))
}
