//! Searches in Appwrite's own lists: each statement has a time limit (`Appwrite\Database\Searches`).
//! Not for the rows and documents of a project's databases.

use std::sync::Arc;
use std::time::Instant;

use futures_util::future::BoxFuture;
use utopia_database::database::Hook;
use utopia_database::event::Event;
use utopia_database::hook::Transform;
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_query::Method;

use crate::database::LIMIT_COUNT;
use crate::platform::Context;

/// PHP: `APP_DATABASE_TIMEOUT_MILLISECONDS_SEARCH`.
const TIMEOUT_MILLISECONDS: i64 = 8_000;

/// Whether one of `queries` is a full-text search, nested ones included.
pub fn searches(queries: &[Query]) -> bool {
    queries.iter().any(|query| searches_fulltext(query))
}

fn searches_fulltext(query: &utopia_query::Query) -> bool {
    matches!(query.method(), Method::Search | Method::NotSearch) || query.nested().any(searches_fulltext)
}

impl Context {
    /// Reads the page of a list of `db` and, with `total`, its count. With a search among
    /// `queries`, each statement has the search timeout.
    pub fn search(
        &self,
        db: &Database,
        collection: &str,
        queries: Vec<Query>,
        total: bool,
    ) -> BoxFuture<'static, utopia_database::Result<(Vec<Document>, i64)>> {
        self.search_with_page_total(db, collection, queries, total, false)
    }

    /// The two plain platform lists can use the size of an incomplete first page as their total.
    pub(crate) fn search_with_page_total(
        &self,
        db: &Database,
        collection: &str,
        queries: Vec<Query>,
        total: bool,
        use_page_total: bool,
    ) -> BoxFuture<'static, utopia_database::Result<(Vec<Document>, i64)>> {
        let (db, collection) = (db.clone(), collection.to_owned());
        let mut search = searches(&queries).then(|| Search {
            db: db.clone(),
            // PHP logs the request a shadow read copies.
            logged: !self.state.is_shadow(),
            project: self.project.id.clone(),
            route: self.route.path(),
            page_ms: None,
            total_ms: None,
        });
        Box::pin(async move {
            let parsed = Query::group_by_type(&queries)?;
            if search.is_some() {
                db.add_hook(Hook::transform(Arc::new(StatementLimit::of(&db))))?;
            }
            let started = Instant::now();
            let page = db.find(&collection, queries, PermissionType::Read).await;
            if let Some(search) = &mut search {
                search.page_ms = Some(started.elapsed().as_millis() as u64);
            }
            let page = page?;
            if !total {
                return Ok((page, 0));
            }
            let size = page.len() as i64;
            if use_page_total
                && parsed.cursor.is_none()
                && parsed.offset.unwrap_or_default() == 0
                && parsed.limit.is_some_and(|limit| size < limit)
            {
                return Ok((page, size.min(LIMIT_COUNT)));
            }
            let started = Instant::now();
            let count = db.count(&collection, parsed.filters, Some(LIMIT_COUNT)).await;
            if let Some(search) = &mut search {
                search.total_ms = Some(started.elapsed().as_millis() as u64);
            }
            Ok((page, count?))
        })
    }
}

/// A search, logged when it ends. A statement its caller left has no time. The page's time
/// includes what the list reads with each of its documents, as the variables of functions and sites.
struct Search {
    db: Database,
    logged: bool,
    project: String,
    route: &'static str,
    page_ms: Option<u64>,
    total_ms: Option<u64>,
}

impl Drop for Search {
    fn drop(&mut self) {
        self.db.remove_hook_class(std::any::type_name::<StatementLimit>());
        if self.logged {
            tracing::info!(
                project = self.project.as_str(),
                route = self.route,
                page_ms = self.page_ms,
                total_ms = self.total_ms,
                "list search"
            );
        }
    }
}

/// Limits the time of each `SELECT` in the statement itself, in milliseconds: the session and its
/// own timeout stay as they are. MySQL reads the hint and MariaDB the `/*M!` comment; to other
/// engines both are comments.
struct StatementLimit(i64);

impl StatementLimit {
    /// The search timeout, or a shorter one `db` has.
    fn of(db: &Database) -> Self {
        let timeout = db.adapter().timeouts().map_or(0, |timeouts| timeouts.timeout(Event::DocumentFind));
        Self(if timeout > 0 { timeout.min(TIMEOUT_MILLISECONDS) } else { TIMEOUT_MILLISECONDS })
    }
}

impl Transform for StatementLimit {
    fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
        // The database's comments come first.
        let mut statement = query.trim_start();
        while let Some((_, rest)) = statement.strip_prefix("/*").and_then(|comment| comment.split_once("*/")) {
            statement = rest.trim_start();
        }
        let Some((select, rest)) = statement.split_at_checked(6) else { return Ok(query) };
        if !select.eq_ignore_ascii_case("SELECT") {
            return Ok(query);
        }
        let comments = &query[..query.len() - statement.len()];
        let (milliseconds, seconds) = (self.0, self.0 as f64 / 1000.0);
        Ok(format!(
            "{comments}/*M!100100 SET STATEMENT max_statement_time={seconds} FOR */ SELECT /*+ MAX_EXECUTION_TIME({milliseconds}) */{rest}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limited(query: &str) -> String {
        StatementLimit(1_500).transform(Event::DocumentFind, query.to_owned()).unwrap()
    }

    #[test]
    fn the_limit_follows_the_first_select_after_the_comments() {
        assert_eq!(
            limited("/* host: SELECT 1 */\n/* project: a */\nSELECT 1 FROM (SELECT 2) AS a"),
            "/* host: SELECT 1 */\n/* project: a */\n/*M!100100 SET STATEMENT max_statement_time=1.5 FOR */ SELECT /*+ MAX_EXECUTION_TIME(1500) */ 1 FROM (SELECT 2) AS a"
        );
    }

    #[test]
    fn other_statements_stay_as_they_are() {
        for query in ["/* a: b */\nUPDATE a SET b = (SELECT 1)", "SHOW TABLES", "", "/* a */"] {
            assert_eq!(limited(query), query);
        }
    }
}
