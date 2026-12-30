//! `Modules/Databases/Http/TablesDB/Transactions`, the legacy API's actions under TablesDB's paths.

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod operations;
pub mod update;

/// The writes' scopes, in PHP's order.
const WRITE: &[&str] = &["documents.write", "rows.write"];
