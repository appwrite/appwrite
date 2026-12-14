//! HTTP actions, one file per route (`Modules/Messaging/Http`).

pub mod messages;
pub mod providers;
pub mod topics;

use utopia_database::Document;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Providers
    providers::list::ROUTE,
    providers::get::ROUTE,
    // Topics
    topics::list::ROUTE,
    topics::get::ROUTE,
    // Subscribers
    topics::subscribers::list::ROUTE,
    topics::subscribers::get::ROUTE,
    // Messages
    messages::list::ROUTE,
    messages::targets::list::ROUTE,
    messages::get::ROUTE,
];

/// `$document->getAttribute($key)` as the string id a `getDocument()` takes.
pub(crate) fn id(document: &Document, key: &str) -> String {
    document.get(key).map(utopia_database::value::to_text).unwrap_or_default()
}
