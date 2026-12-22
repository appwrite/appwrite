//! `PATCH /v1/account/prefs`: `Modules/Account/Http/Account/Prefs/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};

use crate::http::account::{update, updated};
use crate::http::inputs::Preferences;
use crate::{ACCOUNT, audit};

params! { Params {
    prefs: param!("prefs", Preferences, "Prefs key-value JSON object."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/prefs",
    name: "updatePrefs",
    sdk: "updatePrefs",
    scopes: ACCOUNT,
    event: "users.[userId].update.prefs",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Update preferences",
    description: "/docs/references/account/update-prefs.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/prefs`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    context.request_timestamp()?;
    let prefs = params.prefs;
    let mut updates = Document::default();
    // The request model's value: the `json` filter encodes it as PHP does.
    updates.put("prefs", Value::from_json(&prefs));
    let user = update(context, updates).await?;
    updated(context, &user).await
}
