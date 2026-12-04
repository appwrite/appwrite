//! The account and its preferences.

use utopia_http::Response;

use appwrite_core::platform::Context;
use appwrite_core::response::{AccountModel, prefs_value};
use appwrite_core::{Error, ErrorType, Result};

/// `GET /v1/account`.
pub async fn get(context: &mut Context) -> Result<Response> {
    let Some(user) = context.roles_user() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    // `Response::dynamic()`: the impersonated account names its impersonator.
    let impersonator = context.target_user.as_ref().and(context.user.as_ref()).map(|actor| actor.id.as_str());
    Ok(context.ok(&AccountModel { user, render: context.render(), impersonator_user_id: impersonator }))
}

/// `GET /v1/account/prefs`.
pub async fn prefs(context: &mut Context) -> Result<Response> {
    let prefs = context.roles_user().and_then(|user| user.prefs.as_ref());
    Ok(context.ok(&prefs_value(&prefs.cloned())))
}
