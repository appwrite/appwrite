//! `Modules/Sites/Http/Logs`: a site's logs are its executions.

pub mod delete;
pub mod get;
pub mod list;

use php_std::datetime::TzInfo;
use utopia_database::{Database, Document, Value};

use appwrite_compute::executions::store::Store;
use appwrite_core::database::documents::{is_text, sequence_text};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

/// The site a log read names: `site_not_found` when it is missing or disabled, whoever asks.
pub(crate) async fn site(db: &Database, id: &str) -> Result<Document> {
    let site = db.get_document("sites", id, Vec::new(), false).await?;
    let enabled = site.get("enabled").is_some_and(|v| utopia_database::value::to_plain(v).truthy());
    if site.is_empty() || !enabled {
        return Err(Error::new(ErrorType::SiteNotFound));
    }
    Ok(site)
}

/// The log `id` of `site`, or `log_not_found`.
pub(crate) async fn log(context: &ActionContext<'_>, site: &Document, id: &str) -> Result<Document> {
    let log = Store::new(context).get(&context.project().id, id, None).await?;
    if log.is_empty()
        || !is_text(&log, "resourceType", "sites")
        || !is_text(&log, "resourceInternalId", &sequence_text(site))
    {
        return Err(Error::new(ErrorType::LogNotFound));
    }
    Ok(log)
}

/// `$site->getAttribute('timeout', 30)`.
pub(crate) fn timeout(site: &Document) -> i64 {
    match site.get("timeout") {
        None => 30,
        Some(value) => utopia_database::value::to_long(value),
    }
}

/// Marks a `waiting` or `processing` log `failed` when it was created `timeout` seconds ago or
/// more (`time() - strtotime($log->getCreatedAt()) >= $timeout`).
pub(crate) fn fail_when_timed_out(log: &mut Document, timeout: i64) {
    let pending = appwrite_core::database::documents::is_text(log, "status", "waiting")
        || appwrite_core::database::documents::is_text(log, "status", "processing");
    if !pending {
        return;
    }
    let now = php_std::datetime::time();
    let created = log
        .created_at()
        .and_then(|created| php_std::datetime::strtotime(created.as_bytes(), now, &TzInfo::utc()))
        .unwrap_or(0);
    if now.saturating_sub(created) >= timeout {
        log.put("status", Value::from("failed"));
    }
}
