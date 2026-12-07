//! `PATCH /v1/account/prefs`: `Modules/Account/Http/Account/Prefs/Update.php`.

use serde_json::Value as Json;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::{Assoc, Validator};

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, Result};

use crate::http::account::{update, updated};
use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/account/prefs",
    name: "updatePrefs",
    sdk: "updatePrefs",
    scopes: ACCOUNT,
    event: "users.[userId].update.prefs",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/prefs`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let Some(prefs) = context.param("prefs").map(decoded) else {
        return Err(Error::missing_param("prefs"));
    };
    Assoc::default().check(&prefs).map_err(|description| Error::invalid_param("prefs", &description))?;
    let mut updates = Document::default();
    // The request model's value: the `json` filter encodes it as PHP does.
    updates.put("prefs", Value::from_json(&prefs));
    let user = update(context, updates).await?;
    updated(context, &user).await
}

/// A JSON param as the action receives it: an empty object is the empty
/// array, and one nested in it stays an object, which is how it is stored.
fn decoded(value: &Json) -> Json {
    match value {
        Json::Object(fields) if fields.is_empty() => Json::Array(Vec::new()),
        other => other.clone(),
    }
}
