//! `GET /v1/account`: `Modules/Account/Http/Account/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::AccountModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::ACCOUNT;

params! { Params {} }

pub const ROUTE: Route = route!(
    GET "/v1/account",
    name: "get",
    sdk: "get",
    scopes: ACCOUNT,
    summary: "Get account",
    description: "/docs/references/account/get.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("user")],
    serve: Rust(action)
);

/// `GET /v1/account`.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let Some(user) = context.roles_user() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    // `Response::dynamic()`: the impersonated account names its impersonator.
    let impersonator = context.impersonator_id();
    let extension = context.account_model(user).await?;
    Ok(context.ok(&AccountModel {
        user,
        render: context.render(),
        impersonator_user_id: impersonator,
        extension: &extension,
    }))
}
