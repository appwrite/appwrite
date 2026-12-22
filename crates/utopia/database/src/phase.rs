//! How long the steps of a read ran, for the slow-request log: writing a
//! statement's values in, waiting for its rows, turning rows into documents,
//! resolving relationship filters and populating relationships. Counted in
//! the request's [`utopia_pools::Timings`] (with the `pool` feature), so a
//! request that held its thread names the step that did.

use std::time::Duration;
#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
use std::time::Instant;

/// Writing a statement's values into its SQL.
#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) const SQL_BIND: &str = "sql_bind";
/// Sending a statement and reading its rows.
#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) const SQL_QUERY: &str = "sql_query";
/// Turning a read's rows into documents.
#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) const SQL_DECODE: &str = "sql_decode";
/// Turning filters on related attributes into filters on ids, their reads included.
pub(crate) const RELATIONSHIP_FILTERS: &str = "relationship_filters";
/// Populating a read's relationships, their reads included.
pub(crate) const POPULATE: &str = "populate";
/// Casting, decoding and decorating a read's documents.
pub(crate) const DOCUMENTS: &str = "documents";
/// Beginning a transaction (`with_transaction`'s `BEGIN`), which no call times.
pub const SQL_BEGIN: &str = "sql_begin";
/// Committing a transaction (`with_transaction`'s `COMMIT`), which no call times.
pub const SQL_COMMIT: &str = "sql_commit";

/// Counts a stretch of `phase` that took `took`.
pub(crate) fn record(phase: &'static str, took: Duration) {
    #[cfg(feature = "pool")]
    utopia_pools::Timings::phased(phase, took);
    #[cfg(not(feature = "pool"))]
    let _ = (phase, took);
}

/// Runs `f`, counting its time as `phase`.
#[cfg(any(feature = "postgres", feature = "mariadb", feature = "sqlite"))]
pub(crate) fn timed<R>(phase: &'static str, f: impl FnOnce() -> R) -> R {
    let started = Instant::now();
    let result = f();
    record(phase, started.elapsed());
    result
}
