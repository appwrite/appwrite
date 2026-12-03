//! User preferences.

use serde_json::{Map, Value};
use utopia_database::Document;
use utopia_http::Response;
use utopia_validators::object::Assoc;

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::response::prefs_value;
use appwrite_core::validators::uid;

use crate::base;

/// `GET /v1/users/:userId/prefs`.
pub async fn get(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_or_404(context, &user_id, &[]).await?;
    Ok(context.ok(&prefs_value(&user.prefs)))
}

/// `PATCH /v1/users/:userId/prefs`.
pub async fn update(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let prefs = context.required("prefs", &Assoc::default())?;
    let user = base::user_or_404(context, &user_id, &[]).await?;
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
