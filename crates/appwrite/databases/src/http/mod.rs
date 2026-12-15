//! HTTP actions, one file per route (`Modules/Databases/Http`).

pub mod databases;
pub mod tablesdb;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Databases: documents
    databases::collections::documents::list::ROUTE,
    databases::collections::documents::get::ROUTE,
    databases::collections::documents::create::ROUTE,
    databases::collections::documents::update::ROUTE,
    databases::collections::documents::delete::ROUTE,
    // TablesDB: rows
    tablesdb::tables::rows::list::ROUTE,
    tablesdb::tables::rows::get::ROUTE,
    tablesdb::tables::rows::create::ROUTE,
    tablesdb::tables::rows::update::ROUTE,
    tablesdb::tables::rows::delete::ROUTE,
    // Transactions
    databases::transactions::create::ROUTE,
    databases::transactions::get::ROUTE,
    databases::transactions::delete::ROUTE,
    databases::transactions::operations::ROUTE,
    tablesdb::transactions::create::ROUTE,
    tablesdb::transactions::get::ROUTE,
    tablesdb::transactions::delete::ROUTE,
    tablesdb::transactions::operations::ROUTE,
];
