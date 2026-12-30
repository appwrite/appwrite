//! The account switching device of the browser.

pub mod create;
pub mod delete;
pub mod get;
pub mod session;

use std::collections::HashMap;

use utopia_database::Query;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Device, User};
use appwrite_core::database::filters;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::{DeviceModel, Render, SessionModel};

/// `AuthDevice::present()`: each session with the name of its user, the active one marked
/// current, and without the provider's credentials (a device holds other users' sessions). No
/// response filter rewrites the sessions of a device, so they render in the latest format.
fn model<'a>(
    context: &ActionContext<'_>,
    device: &'a Device,
    names: &'a HashMap<String, String>,
    countries: &'a [String],
) -> DeviceModel<'a> {
    let render = context.render();
    let attributes = context.session_attributes();
    let active = device.active_session_id.as_deref().unwrap_or("");
    let sessions = device
        .sessions
        .iter()
        .zip(countries)
        .map(|(session, country)| SessionModel {
            session,
            user_name: names.get(session.user_id.as_str()).map(String::as_str).unwrap_or(""),
            country_name: country,
            current: session.id == active,
            secret: None,
            render: Render { sensitive: render.sensitive, hide_credentials: true, format: None },
            attributes,
        })
        .collect();
    DeviceModel { device, sessions, render }
}

/// The country name of each session of `device`.
fn countries(context: &ActionContext<'_>, device: &Device) -> Vec<String> {
    device.sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect()
}

/// `AuthDevice::userNames()`: the name of each user `device` holds a session of, by ID, read
/// with authorization skipped. Only the name is read: none of the users'
/// sub-queries run.
async fn user_names(context: &mut ActionContext<'_>, device: &Device) -> Result<HashMap<String, String>> {
    let mut distinct: Vec<&str> = Vec::new();
    for id in device.sessions.iter().map(|session| session.user_id.as_str()) {
        if !id.is_empty() && !distinct.contains(&id) {
            distinct.push(id);
        }
    }
    if distinct.is_empty() {
        return Ok(HashMap::new());
    }
    let db = context.db()?;
    let queries = vec![Query::limit(distinct.len() as i64), Query::equal("$id", distinct)];
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    let users = db
        .authorization()
        .skip(db.skip_filters(Some(skipped.as_slice()), documents::find::<User>(&db, "users", queries)))
        .await?;
    Ok(users.into_iter().map(|user| (user.id, user.name.unwrap_or_default())).collect())
}
