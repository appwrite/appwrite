//! `GET /v1/users/:userId/targets/:targetId`: `Modules/Users/Http/Users/Targets/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::READ;
use crate::base;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    target_id: param!("targetId", Uid, "Target ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/targets/:targetId",
    name: "getUserTarget",
    sdk: "getTarget",
    scopes: READ,
    summary: "Get user target",
    description: "Get a user's push notification target by ID.",
    group: "targets",
    auth: &["Key", "Admin"],
    params: Params,
    responses: &[ok!("target")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/targets/:targetId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let target = user.target(&params.target_id).ok_or_else(|| Error::new(ErrorType::UserTargetNotFound))?;
    Ok(context.ok(&TargetModel { target }))
}
