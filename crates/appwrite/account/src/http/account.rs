//! The account and its preferences.

use serde_json::Value as Json;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::{Assoc, Text, Validator};

use appwrite_core::database::documents::User;
use appwrite_core::platform::Context;
use appwrite_core::response::{AccountModel, prefs_value};
use appwrite_core::{Error, ErrorType, Result};

/// `$dbForProject->updateDocument('users', $user->getId(), $updates)`: the
/// caller as stored. Its sub-queries run as PHP's do: the update takes the
/// sessions and targets it reads for a change, so `$updatedAt` moves on a
/// write that changes nothing else.
pub(crate) async fn update(context: &mut Context, updates: Document) -> Result<User> {
    let Some(id) = context.user.as_ref().map(|user| user.id.clone()) else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    let updated = context.db()?.update_document("users", &id, updates).await?;
    if updated.is_empty() {
        return Err(Error::new(ErrorType::UserNotFound));
    }
    Ok(User::from(&updated))
}

/// The account after a write, with the write's `userId` event param. An
/// impersonator writes nothing here, so the account names none.
pub(crate) fn updated(context: &mut Context, user: &User) -> Response {
    context.event_param("userId", user.id.clone());
    context.ok(&AccountModel { user, render: context.render(), impersonator_user_id: None })
}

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

/// `PATCH /v1/account/name`.
pub async fn update_name(context: &mut Context) -> Result<Response> {
    let name = context.required_str("name", &Text::new(128))?;
    let mut updates = Document::default();
    updates.put("name", Value::from(name.as_str()));
    let user = update(context, updates).await?;
    // PHP renames its `$user`: the event and the audit name the actor anew.
    if let Some(actor) = context.user.as_mut() {
        actor.name = user.name.clone();
    }
    Ok(updated(context, &user))
}

/// A JSON param as the action receives it: an empty object is the empty
/// array, and one nested in it stays an object, which is how it is stored.
fn decoded(value: &Json) -> Json {
    match value {
        Json::Object(fields) if fields.is_empty() => Json::Array(Vec::new()),
        other => other.clone(),
    }
}

/// `PATCH /v1/account/prefs`.
pub async fn update_prefs(context: &mut Context) -> Result<Response> {
    let Some(prefs) = context.param("prefs").map(decoded) else {
        return Err(Error::missing_param("prefs"));
    };
    Assoc::default().check(&prefs).map_err(|description| Error::invalid_param("prefs", &description))?;
    let mut updates = Document::default();
    // The request model's value: the `json` filter encodes it as PHP does.
    updates.put("prefs", Value::from_json(&prefs));
    let user = update(context, updates).await?;
    Ok(updated(context, &user))
}
