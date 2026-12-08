//! HTTP actions, one file per route (`Modules/Messaging/Http`).

pub mod messages;
pub mod providers;
pub mod topics;

use utopia_database::validator::uid::Uid;
use utopia_database::{Database, Document, Value};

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

/// `new UID($dbForProject->getMaxUidLength())`.
pub(crate) fn uid(db: &Database) -> Uid {
    Uid::new(db.max_uid_length())
}

/// `$document->getSequence()`, as the string PHP holds it.
pub(crate) fn sequence(document: &Document) -> String {
    document.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// `$document->getAttribute($key) === $text`: a string equal to `text`.
pub(crate) fn is_text(document: &Document, key: &str, text: &str) -> bool {
    matches!(document.get(key), Some(Value::Str(value)) if value.as_bytes() == text.as_bytes())
}

/// `$document->getAttribute($key)` as the string id a `getDocument()` takes.
pub(crate) fn id(document: &Document, key: &str) -> String {
    document.get(key).map(utopia_database::value::to_text).unwrap_or_default()
}
