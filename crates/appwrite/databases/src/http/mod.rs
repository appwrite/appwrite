//! HTTP actions, one file per route (`Modules/Databases/Http`).

mod database_fields;
pub mod databases;
pub mod documentsdb;
mod schema;
pub mod tablesdb;
pub mod vectorsdb;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Databases: documents
    databases::collections::documents::list::ROUTE,
    databases::collections::documents::query::ROUTE,
    databases::collections::documents::get::ROUTE,
    databases::collections::documents::create::ROUTE,
    databases::collections::documents::update::ROUTE,
    databases::collections::documents::delete::ROUTE,
    databases::collections::documents::upsert::ROUTE,
    databases::collections::documents::increment::ROUTE,
    databases::collections::documents::decrement::ROUTE,
    // TablesDB: rows
    tablesdb::tables::rows::list::ROUTE,
    tablesdb::tables::rows::query::ROUTE,
    tablesdb::tables::rows::get::ROUTE,
    tablesdb::tables::rows::create::ROUTE,
    tablesdb::tables::rows::update::ROUTE,
    tablesdb::tables::rows::delete::ROUTE,
    tablesdb::tables::rows::upsert::ROUTE,
    tablesdb::tables::rows::increment::ROUTE,
    tablesdb::tables::rows::decrement::ROUTE,
    // Transactions
    databases::transactions::list::ROUTE,
    databases::transactions::create::ROUTE,
    databases::transactions::get::ROUTE,
    databases::transactions::delete::ROUTE,
    databases::transactions::operations::ROUTE,
    tablesdb::transactions::list::ROUTE,
    tablesdb::transactions::create::ROUTE,
    tablesdb::transactions::get::ROUTE,
    tablesdb::transactions::delete::ROUTE,
    tablesdb::transactions::operations::ROUTE,
    databases::list::ROUTE,
    databases::get::ROUTE,
    databases::collections::list::ROUTE,
    databases::collections::get::ROUTE,
    databases::collections::attributes::list::ROUTE,
    databases::collections::attributes::get::ROUTE,
    databases::collections::indexes::list::ROUTE,
    databases::collections::indexes::get::ROUTE,
    tablesdb::list::ROUTE,
    tablesdb::get::ROUTE,
    tablesdb::tables::list::ROUTE,
    tablesdb::tables::get::ROUTE,
    tablesdb::tables::columns::list::ROUTE,
    tablesdb::tables::columns::get::ROUTE,
    tablesdb::tables::indexes::list::ROUTE,
    tablesdb::tables::indexes::get::ROUTE,
    documentsdb::transactions::list::ROUTE,
    documentsdb::transactions::get::ROUTE,
    vectorsdb::transactions::list::ROUTE,
    vectorsdb::transactions::get::ROUTE,
    databases::create::ROUTE,
    databases::update::ROUTE,
    databases::delete::ROUTE,
    tablesdb::create::ROUTE,
    tablesdb::update::ROUTE,
    tablesdb::delete::ROUTE,
    documentsdb::list::ROUTE,
    documentsdb::get::ROUTE,
    documentsdb::create::ROUTE,
    documentsdb::update::ROUTE,
    documentsdb::delete::ROUTE,
    vectorsdb::list::ROUTE,
    vectorsdb::get::ROUTE,
    vectorsdb::create::ROUTE,
    vectorsdb::update::ROUTE,
    vectorsdb::delete::ROUTE,
];
