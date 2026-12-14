//! `GET /v1/users/:userId/prefs`: `Modules/Users/Http/Users/Prefs/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::prefs_value;
use appwrite_core::validators::uid;

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/prefs",
    name: "getUserPrefs",
    sdk: "getPrefs",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/prefs`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_or_404(context, &user_id).await?;
    Ok(context.ok(&prefs_value(&user.prefs)))
}
