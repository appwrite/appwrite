//! `GET /v1/account/prefs`: `Modules/Account/Http/Account/Prefs/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::PreferencesModel;
use appwrite_core::{ok, params};

use crate::ACCOUNT;

params! { Params {} }

pub const ROUTE: Route = route!(
    GET "/v1/account/prefs",
    name: "getPrefs",
    sdk: "getPrefs",
    scopes: ACCOUNT,
    summary: "Get account preferences",
    description: "/docs/references/account/get-prefs.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("preferences")],
    serve: Rust(action)
);

/// `GET /v1/account/prefs`.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let prefs =
        context.roles_user().map(|user| PreferencesModel::from(&user.prefs)).unwrap_or(PreferencesModel::Empty {});
    Ok(context.ok(&prefs))
}
