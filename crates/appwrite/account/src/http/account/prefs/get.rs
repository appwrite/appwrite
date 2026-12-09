//! `GET /v1/account/prefs`: `Modules/Account/Http/Account/Prefs/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::prefs_value;

use crate::ACCOUNT;

pub const ROUTE: Route = route!(
    GET "/v1/account/prefs",
    name: "getPrefs",
    sdk: "getPrefs",
    scopes: ACCOUNT,
    action: action
);

/// `GET /v1/account/prefs`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let prefs = context.roles_user().and_then(|user| user.prefs.as_ref());
    Ok(context.ok(&prefs_value(&prefs.cloned())))
}
