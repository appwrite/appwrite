//! `GET /v1/account`: `Modules/Account/Http/Account/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::response::AccountModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::ACCOUNT;

pub const ROUTE: Route = route!(
    GET "/v1/account",
    name: "get",
    sdk: "get",
    scopes: ACCOUNT,
    action: action
);

/// `GET /v1/account`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let Some(user) = context.roles_user() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    // `Response::dynamic()`: the impersonated account names its impersonator.
    let impersonator = context.target_user.as_ref().and(context.user.as_ref()).map(|actor| actor.id.as_str());
    let extension = context.state.hooks.account_model(context, user).await?;
    Ok(context.ok(&AccountModel {
        user,
        render: context.render(),
        impersonator_user_id: impersonator,
        extension: &extension,
    }))
}
