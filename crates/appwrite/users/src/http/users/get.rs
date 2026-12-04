//! `GET /v1/users/:userId`: `Modules/Users/Http/Users/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::UserModel;
use appwrite_core::validators::uid;

use crate::READ;
use crate::base::{self};

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId",
    name: "getUser",
    sdk: "get",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_or_404(context, &user_id).await?;
    Ok(context.ok(&UserModel { user: &user, render: context.render() }))
}
