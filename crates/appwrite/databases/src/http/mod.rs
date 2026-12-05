//! HTTP actions, one file per route (`Modules/Databases/Http`).

pub mod databases;
pub mod tablesdb;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Databases: documents
    databases::collections::documents::get::ROUTE,
    // TablesDB: rows
    tablesdb::tables::rows::get::ROUTE,
];
