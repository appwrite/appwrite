//! HTTP actions, one file per route (`Modules/Sites/Http`).

pub mod deployments;
pub mod logs;
pub mod sites;
pub mod variables;

use utopia_database::validator::uid::Uid;
use utopia_database::{Database, Document, Value};

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

pub const ROUTES: &[Route] = &[
    // Sites
    sites::get::ROUTE,
    sites::list::ROUTE,
    // Deployments
    deployments::get::ROUTE,
    deployments::list::ROUTE,
    // Logs
    logs::get::ROUTE,
    logs::list::ROUTE,
    // Variables
    variables::get::ROUTE,
    variables::list::ROUTE,
];

/// `new UID($dbForProject->getMaxUidLength())`.
pub(crate) fn uid(db: &Database) -> Uid {
    Uid::new(db.max_uid_length())
}

/// `$dbForProject->getDocument('sites', $siteId)`, or `site_not_found`.
pub(crate) async fn site(db: &Database, id: &str) -> Result<Document> {
    let site = db.get_document("sites", id, Vec::new(), false).await?;
    if site.is_empty() {
        return Err(Error::new(ErrorType::SiteNotFound));
    }
    Ok(site)
}

/// `$document->getSequence()`, as the string PHP holds it.
pub(crate) fn sequence(document: &Document) -> String {
    document.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// `$document->getAttribute($key) === $text`: a string equal to `text`.
pub(crate) fn is_text(document: &Document, key: &str, text: &str) -> bool {
    matches!(document.get(key), Some(Value::Str(value)) if value.as_bytes() == text.as_bytes())
}

/// `Query::equal('resourceInternalId', [$site->getSequence()])`.
pub(crate) fn resource_internal_id(site: &Document) -> utopia_database::Query {
    utopia_database::Query::equal("resourceInternalId", [sequence(site)])
}

/// A query value as text (`(string)`).
pub(crate) fn text(value: &utopia_query::Value) -> String {
    utopia_database::value::to_text(&utopia_database::value::from_query(value))
}

/// The `siteId` parameter's site.
pub(crate) async fn site_param(context: &mut Context) -> Result<(Database, Document)> {
    let db = context.db()?;
    let id = context.required_str("siteId", &uid(&db))?;
    let site = site(&db, &id).await?;
    Ok((db, site))
}
