//! Notifications routes in service order.
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, Input, Parameter, QueryList, Uid};
use appwrite_core::platform::{ActionContext, Context, Group, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use serde_json::{Value, json};
use utopia_database::{Database, Document, Query};
use utopia_http::Method;
use utopia_validators::object::Boolean;

use crate::events;
use crate::model::{Notification, NotificationList};

const NOTIFICATIONS: &str = "notifications";

/// The new read status. It has no default.
struct Read;
impl Input for Read {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(context.required(name, &Boolean::STRICT)?.as_bool().unwrap_or(false))
    }
}
impl Parameter for Read {
    fn metadata(&self) -> Value {
        json!({"validator":"Boolean","default":null,"loose":false})
    }
}

/// A user's personal inbox. Even a notification of their team is not in it.
fn inbox(user: &str) -> [Query; 3] {
    [Query::equal("channel", ["console"]), Query::equal("resourceType", ["users"]), Query::equal("resourceId", [user])]
}

/// The signed-in console user's ID.
fn owner(ctx: &ActionContext<'_>) -> Result<String> {
    ctx.user()
        .filter(|user| ctx.project().is_console() && !user.id.is_empty())
        .map(|user| user.id.clone())
        .ok_or_else(|| Error::new(ErrorType::UserUnauthorized))
}

/// Reading a notification does not change it, so it keeps its place in the Console inbox, which
/// lists the latest changes first.
async fn mark(db: &Database, notification: &Document, read: bool) -> Result<Notification> {
    let mut updates = Document::default();
    updates.put("read", read.into());
    if let Some(at) = notification.get("$updatedAt") {
        updates.put("$updatedAt", at.clone());
    }
    let updated = db.with_preserve_dates(true, db.update_document(NOTIFICATIONS, notification.id(), updates)).await?;
    Ok(Notification::from(&updated))
}

const GROUPS: &[Group] = &[Group::Api, Group::Notifications];

pub mod bulk;
pub mod list;
pub mod logos;
pub mod update;

pub(crate) const ROUTES: &[Route] = &[list::ROUTE, update::ROUTE, bulk::update::ROUTE, logos::appwrite::get::ROUTE];
