//! `PATCH /v1/users/:userId/prefs`: `Modules/Users/Http/Users/Prefs/Update.php`.

use serde_json::Value;
use utopia_database::Value as DbValue;
use utopia_http::Response;

use appwrite_core::platform::params::{Assoc, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{PreferencesModel, UserModel};
use appwrite_core::{Result, ok, params};

use crate::WRITE;
use crate::http::users::update_attribute;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    prefs: param!("prefs", Assoc, "Prefs key-value JSON object."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/prefs",
    name: "updateUserPrefs",
    sdk: "updatePrefs",
    scopes: WRITE,
    summary: "Update user preferences",
    description: "Update the user preferences by its unique ID. The object you pass is stored as is, and replaces any previous value. The maximum allowed prefs size is 64kB and throws error if exceeded.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("preferences")],
    event: "users.[userId].update.prefs",
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/prefs`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    // PHP stores an empty object as an empty array, but returns an object.
    let stored = match &params.prefs {
        Value::Object(fields) if fields.is_empty() => DbValue::from_json(&Value::Array(Vec::new())),
        prefs => DbValue::from_json(prefs),
    };
    let user = update_attribute(context, &params.user_id, "prefs", stored).await?;
    context.event_payload(&UserModel { user: &user, render: context.render() });
    let body = match &params.prefs {
        Value::Object(fields) => PreferencesModel::Object(fields),
        _ => PreferencesModel::Empty {},
    };
    Ok(context.ok(&body))
}
