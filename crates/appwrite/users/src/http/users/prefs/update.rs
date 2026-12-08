//! `PATCH /v1/users/:userId/prefs`: `Modules/Users/Http/Users/Prefs/Update.php`.

use serde_json::{Map, Value};
use utopia_database::Document;
use utopia_http::Response;
use utopia_validators::object::Assoc;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::WRITE;
use crate::base;

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/prefs",
    name: "updateUserPrefs",
    sdk: "updatePrefs",
    scopes: WRITE,
    event: "users.[userId].update.prefs",
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/prefs`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let prefs = context.required("prefs", &Assoc::default())?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    let mut updates = Document::default();
    // The request model's value: the `json` filter encodes it as PHP does.
    let stored = if prefs.as_object().is_some_and(Map::is_empty) { Value::Array(Vec::new()) } else { prefs.clone() };
    updates.put("prefs", utopia_database::Value::from_json(&stored));
    let updated = base::update_user(context, &user.id, updates, &[base::TARGETS]).await?;
    context.event_param("userId", updated.id.clone());
    let payload = base::user_payload(context, &updated);
    context.events.payload = Some(payload);
    let body = match prefs {
        Value::Object(m) if !m.is_empty() => Value::Object(m),
        _ => Value::Object(Map::new()),
    };
    Ok(context.ok(&body))
}
