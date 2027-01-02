//! The Databases module (`src/Appwrite/Platform/Modules/Databases`): schema and document reads,
//! single document writes and transactions (list, create, get, delete and stage) for the legacy Databases API
//! (`/v1/databases`) and their TablesDB names (`/v1/tablesdb`).
//!
//! PHP serves both APIs with the same actions: each TablesDB action extends the legacy one and
//! only renames (`rows`, `tableId`, `rowId`), so each pair here is one implementation called
//! with its [`Api`]. Every route keeps the PHP contract: path, parameters and validators (in
//! declaration order), scopes, labels, errors, the response model and the usage it records.
//! What PHP serves that this port does not is refused as not implemented, naming one of
//! [`unported::Unported`]'s reasons.
#![forbid(unsafe_code)]

use appwrite_core::platform::{Group, Labels, Module, Route};

/// The Databases module.
pub struct Databases;

const GROUPS: &[Group] = &[Group::Api, Group::Database];
const DOCUMENTS_READ: &[&str] = &["documents.read"];
const ROWS_READ: &[&str] = &["rows.read", "documents.read"];
const DOCUMENTS_WRITE: &[&str] = &["documents.write"];
const ROWS_WRITE: &[&str] = &["rows.write", "documents.write"];

/// `resourceType` = `RESOURCE_TYPE_DATABASES`; the reads every route makes start while the
/// request is authenticated ([`read_ahead`]).
const LABELS: Labels =
    Labels { resource_type: Some("databases"), read_ahead: Some(read_ahead::read_ahead), ..Labels::NONE };

/// [`LABELS`] of DocumentsDB and VectorsDB.
const PRODUCT_LABELS: Labels = Labels { read_ahead: Some(read_ahead::product), ..LABELS };

mod api;
mod commit;
pub mod encrypted_rows;
mod http;
pub mod list_cache;
mod metadata;
mod model;
mod read_ahead;
mod readback;
mod receipt;
mod related;
mod staging;
mod transaction;
pub mod unported;
mod write;

pub use api::Api;

impl Module for Databases {
    fn name(&self) -> &'static str {
        "databases"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_keep_their_order() {
        let routes = Databases.routes();
        let routes: Vec<(&str, &str, &str, &str, &str)> = routes
            .iter()
            .map(|route| (route.method().as_str(), route.path(), route.name(), route.namespace(), route.sdk_method()))
            .collect();
        let expected = [
            (
                "GET",
                "/v1/databases/:databaseId/collections/:collectionId/documents",
                "listDocuments",
                "databases",
                "listDocuments",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/documents/query",
                "createDocumentsQuery",
                "databases",
                "createQuery",
            ),
            (
                "GET",
                "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
                "getDocument",
                "databases",
                "getDocument",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/documents",
                "createDocument",
                "databases",
                "createDocument",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
                "updateDocument",
                "databases",
                "updateDocument",
            ),
            (
                "DELETE",
                "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
                "deleteDocument",
                "databases",
                "deleteDocument",
            ),
            (
                "PUT",
                "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
                "upsertDocument",
                "databases",
                "upsertDocument",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId/:attribute/increment",
                "incrementDocumentAttribute",
                "databases",
                "incrementDocumentAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId/:attribute/decrement",
                "decrementDocumentAttribute",
                "databases",
                "decrementDocumentAttribute",
            ),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/rows", "listRows", "tablesDB", "listRows"),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/rows/query",
                "createRowsQuery",
                "tablesDB",
                "createQuery",
            ),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId", "getRow", "tablesDB", "getRow"),
            ("POST", "/v1/tablesdb/:databaseId/tables/:tableId/rows", "createRow", "tablesDB", "createRow"),
            ("PATCH", "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId", "updateRow", "tablesDB", "updateRow"),
            ("DELETE", "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId", "deleteRow", "tablesDB", "deleteRow"),
            ("PUT", "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId", "upsertRow", "tablesDB", "upsertRow"),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column/increment",
                "incrementRowColumn",
                "tablesDB",
                "incrementRowColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column/decrement",
                "decrementRowColumn",
                "tablesDB",
                "decrementRowColumn",
            ),
            ("GET", "/v1/databases/transactions", "listDatabasesTransactions", "databases", "listTransactions"),
            ("POST", "/v1/databases/transactions", "createDatabasesTransaction", "databases", "createTransaction"),
            (
                "GET",
                "/v1/databases/transactions/:transactionId",
                "getDatabasesTransaction",
                "databases",
                "getTransaction",
            ),
            (
                "DELETE",
                "/v1/databases/transactions/:transactionId",
                "deleteDatabasesTransaction",
                "databases",
                "deleteTransaction",
            ),
            (
                "POST",
                "/v1/databases/transactions/:transactionId/operations",
                "createDatabasesTransactionOperations",
                "databases",
                "createOperations",
            ),
            ("GET", "/v1/tablesdb/transactions", "listTransactions", "tablesDB", "listTransactions"),
            ("POST", "/v1/tablesdb/transactions", "createTransaction", "tablesDB", "createTransaction"),
            ("GET", "/v1/tablesdb/transactions/:transactionId", "getTransaction", "tablesDB", "getTransaction"),
            (
                "DELETE",
                "/v1/tablesdb/transactions/:transactionId",
                "deleteTransaction",
                "tablesDB",
                "deleteTransaction",
            ),
            (
                "POST",
                "/v1/tablesdb/transactions/:transactionId/operations",
                "createOperations",
                "tablesDB",
                "createOperations",
            ),
            ("GET", "/v1/databases", "listDatabases", "databases", "list"),
            ("GET", "/v1/databases/:databaseId", "getDatabase", "databases", "get"),
            ("GET", "/v1/databases/:databaseId/collections", "listCollections", "databases", "listCollections"),
            (
                "GET",
                "/v1/databases/:databaseId/collections/:collectionId",
                "getCollection",
                "databases",
                "getCollection",
            ),
            (
                "GET",
                "/v1/databases/:databaseId/collections/:collectionId/attributes",
                "listAttributes",
                "databases",
                "listAttributes",
            ),
            (
                "GET",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/:key",
                "getAttribute",
                "databases",
                "getAttribute",
            ),
            (
                "GET",
                "/v1/databases/:databaseId/collections/:collectionId/indexes",
                "listIndexes",
                "databases",
                "listIndexes",
            ),
            (
                "GET",
                "/v1/databases/:databaseId/collections/:collectionId/indexes/:key",
                "getIndex",
                "databases",
                "getIndex",
            ),
            ("GET", "/v1/tablesdb", "listTablesDatabases", "tablesDB", "list"),
            ("GET", "/v1/tablesdb/:databaseId", "getTablesDatabase", "tablesDB", "get"),
            ("GET", "/v1/tablesdb/:databaseId/tables", "listTables", "tablesDB", "listTables"),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId", "getTable", "tablesDB", "getTable"),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/columns", "listColumns", "tablesDB", "listColumns"),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/columns/:key", "getColumn", "tablesDB", "getColumn"),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/indexes", "listColumnIndexes", "tablesDB", "listIndexes"),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/indexes/:key", "getColumnIndex", "tablesDB", "getIndex"),
            ("GET", "/v1/documentsdb/transactions", "listDocumentsDBTransactions", "documentsDB", "listTransactions"),
            (
                "GET",
                "/v1/documentsdb/transactions/:transactionId",
                "getDocumentsDBTransaction",
                "documentsDB",
                "getTransaction",
            ),
            ("GET", "/v1/vectorsdb/transactions", "listVectorsDBTransactions", "vectorsDB", "listTransactions"),
            (
                "GET",
                "/v1/vectorsdb/transactions/:transactionId",
                "getVectorsDBTransaction",
                "vectorsDB",
                "getTransaction",
            ),
            ("POST", "/v1/databases", "createDatabase", "databases", "create"),
            ("PUT", "/v1/databases/:databaseId", "updateDatabase", "databases", "update"),
            ("DELETE", "/v1/databases/:databaseId", "deleteDatabase", "databases", "delete"),
            ("POST", "/v1/tablesdb", "createTablesDatabase", "tablesDB", "create"),
            ("PUT", "/v1/tablesdb/:databaseId", "updateTablesDatabase", "tablesDB", "update"),
            ("DELETE", "/v1/tablesdb/:databaseId", "deleteTablesDatabase", "tablesDB", "delete"),
            ("GET", "/v1/documentsdb", "listDocumentsDBDatabases", "documentsDB", "list"),
            ("GET", "/v1/documentsdb/:databaseId", "getDocumentsDBDatabase", "documentsDB", "get"),
            ("POST", "/v1/documentsdb", "createDocumentsDBDatabase", "documentsDB", "create"),
            ("PUT", "/v1/documentsdb/:databaseId", "updateDocumentsDBDatabase", "documentsDB", "update"),
            ("DELETE", "/v1/documentsdb/:databaseId", "deleteDocumentsDBDatabase", "documentsDB", "delete"),
            ("GET", "/v1/vectorsdb", "listVectorsDBDatabases", "vectorsDB", "list"),
            ("GET", "/v1/vectorsdb/:databaseId", "getVectorsDBDatabase", "vectorsDB", "get"),
            ("POST", "/v1/vectorsdb", "createVectorsDBDatabase", "vectorsDB", "create"),
            ("PUT", "/v1/vectorsdb/:databaseId", "updateVectorsDBDatabase", "vectorsDB", "update"),
            ("DELETE", "/v1/vectorsdb/:databaseId", "deleteVectorsDBDatabase", "vectorsDB", "delete"),
            (
                "GET",
                "/v1/documentsdb/:databaseId/collections/:collectionId",
                "getDocumentsDBCollection",
                "documentsDB",
                "getCollection",
            ),
            (
                "GET",
                "/v1/documentsdb/:databaseId/collections",
                "listDocumentsDBCollections",
                "documentsDB",
                "listCollections",
            ),
            (
                "GET",
                "/v1/documentsdb/:databaseId/collections/:collectionId/indexes/:key",
                "getDocumentsDBIndex",
                "documentsDB",
                "getIndex",
            ),
            (
                "GET",
                "/v1/documentsdb/:databaseId/collections/:collectionId/indexes",
                "listDocumentsDBIndexes",
                "documentsDB",
                "listIndexes",
            ),
            (
                "GET",
                "/v1/vectorsdb/:databaseId/collections/:collectionId",
                "getVectorsDBCollection",
                "vectorsDB",
                "getCollection",
            ),
            (
                "GET",
                "/v1/vectorsdb/:databaseId/collections",
                "listVectorsDBCollections",
                "vectorsDB",
                "listCollections",
            ),
            (
                "GET",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/indexes/:key",
                "getVectorsDBIndex",
                "vectorsDB",
                "getIndex",
            ),
            (
                "GET",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/indexes",
                "listVectorsDBIndexes",
                "vectorsDB",
                "listIndexes",
            ),
            (
                "DELETE",
                "/v1/databases/:databaseId/collections/:collectionId",
                "deleteCollection",
                "databases",
                "deleteCollection",
            ),
            (
                "DELETE",
                "/v1/databases/:databaseId/collections/:collectionId/indexes/:key",
                "deleteIndex",
                "databases",
                "deleteIndex",
            ),
            ("DELETE", "/v1/tablesdb/:databaseId/tables/:tableId", "deleteTable", "tablesDB", "deleteTable"),
            (
                "DELETE",
                "/v1/tablesdb/:databaseId/tables/:tableId/indexes/:key",
                "deleteColumnIndex",
                "tablesDB",
                "deleteIndex",
            ),
            (
                "DELETE",
                "/v1/documentsdb/:databaseId/collections/:collectionId",
                "deleteDocumentsDBCollection",
                "documentsDB",
                "deleteCollection",
            ),
            (
                "DELETE",
                "/v1/documentsdb/:databaseId/collections/:collectionId/indexes/:key",
                "deleteDocumentsDBIndex",
                "documentsDB",
                "deleteIndex",
            ),
            (
                "DELETE",
                "/v1/vectorsdb/:databaseId/collections/:collectionId",
                "deleteVectorsDBCollection",
                "vectorsDB",
                "deleteCollection",
            ),
            (
                "DELETE",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/indexes/:key",
                "deleteVectorsDBIndex",
                "vectorsDB",
                "deleteIndex",
            ),
            (
                "PATCH",
                "/v1/databases/transactions/:transactionId",
                "updateDatabasesTransaction",
                "databases",
                "updateTransaction",
            ),
            ("PATCH", "/v1/tablesdb/transactions/:transactionId", "updateTransaction", "tablesDB", "updateTransaction"),
            (
                "POST",
                "/v1/documentsdb/transactions",
                "createDocumentsDBTransaction",
                "documentsDB",
                "createTransaction",
            ),
            (
                "PATCH",
                "/v1/documentsdb/transactions/:transactionId",
                "updateDocumentsDBTransaction",
                "documentsDB",
                "updateTransaction",
            ),
            (
                "DELETE",
                "/v1/documentsdb/transactions/:transactionId",
                "deleteDocumentsDBTransaction",
                "documentsDB",
                "deleteTransaction",
            ),
            ("POST", "/v1/vectorsdb/transactions", "createVectorsDBTransaction", "vectorsDB", "createTransaction"),
            (
                "PATCH",
                "/v1/vectorsdb/transactions/:transactionId",
                "updateVectorsDBTransaction",
                "vectorsDB",
                "updateTransaction",
            ),
            (
                "DELETE",
                "/v1/vectorsdb/transactions/:transactionId",
                "deleteVectorsDBTransaction",
                "vectorsDB",
                "deleteTransaction",
            ),
            (
                "POST",
                "/v1/documentsdb/transactions/:transactionId/operations",
                "createDocumentsDBOperations",
                "documentsDB",
                "createOperations",
            ),
            (
                "POST",
                "/v1/vectorsdb/transactions/:transactionId/operations",
                "createVectorsDBOperations",
                "vectorsDB",
                "createOperations",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/indexes",
                "createIndex",
                "databases",
                "createIndex",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/indexes",
                "createColumnIndex",
                "tablesDB",
                "createIndex",
            ),
            (
                "POST",
                "/v1/documentsdb/:databaseId/collections/:collectionId/indexes",
                "createDocumentsDBIndex",
                "documentsDB",
                "createIndex",
            ),
            (
                "POST",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/indexes",
                "createVectorsDBIndex",
                "vectorsDB",
                "createIndex",
            ),
            (
                "PATCH",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId/:attribute/increment",
                "incrementDocumentsDBDocumentAttribute",
                "documentsDB",
                "incrementDocumentAttribute",
            ),
            (
                "PATCH",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId/:attribute/decrement",
                "decrementDocumentsDBDocumentAttribute",
                "documentsDB",
                "decrementDocumentAttribute",
            ),
            (
                "DELETE",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "deleteDocumentsDBDocument",
                "documentsDB",
                "deleteDocument",
            ),
            (
                "DELETE",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
                "deleteDocumentsDBDocuments",
                "documentsDB",
                "deleteDocuments",
            ),
            (
                "DELETE",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "deleteVectorsDBDocument",
                "vectorsDB",
                "deleteDocument",
            ),
            (
                "DELETE",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents",
                "deleteVectorsDBDocuments",
                "vectorsDB",
                "deleteDocuments",
            ),
            (
                "PATCH",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
                "updateDocumentsDBDocuments",
                "documentsDB",
                "updateDocuments",
            ),
            (
                "PUT",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
                "upsertDocumentsDBDocuments",
                "documentsDB",
                "upsertDocuments",
            ),
            (
                "PATCH",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents",
                "updateVectorsDBDocuments",
                "vectorsDB",
                "updateDocuments",
            ),
            (
                "PUT",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents",
                "upsertVectorsDBDocuments",
                "vectorsDB",
                "upsertDocuments",
            ),
            (
                "PATCH",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "updateDocumentsDBDocument",
                "documentsDB",
                "updateDocument",
            ),
            (
                "PUT",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "upsertDocumentsDBDocument",
                "documentsDB",
                "upsertDocument",
            ),
            (
                "PATCH",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "updateVectorsDBDocument",
                "vectorsDB",
                "updateDocument",
            ),
            (
                "PUT",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "upsertVectorsDBDocument",
                "vectorsDB",
                "upsertDocument",
            ),
            (
                "POST",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
                "createDocumentsDBDocument",
                "documentsDB",
                "createDocument",
            ),
            (
                "POST",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents",
                "createVectorsDBDocument",
                "vectorsDB",
                "createDocument",
            ),
            (
                "PUT",
                "/v1/databases/:databaseId/collections/:collectionId",
                "updateCollection",
                "databases",
                "updateCollection",
            ),
            ("PUT", "/v1/tablesdb/:databaseId/tables/:tableId", "updateTable", "tablesDB", "updateTable"),
            (
                "PUT",
                "/v1/documentsdb/:databaseId/collections/:collectionId",
                "updateDocumentsDBCollection",
                "documentsDB",
                "updateCollection",
            ),
            (
                "PUT",
                "/v1/vectorsdb/:databaseId/collections/:collectionId",
                "updateVectorsDBCollection",
                "vectorsDB",
                "updateCollection",
            ),
            ("POST", "/v1/databases/:databaseId/collections", "createCollection", "databases", "createCollection"),
            ("POST", "/v1/tablesdb/:databaseId/tables", "createTable", "tablesDB", "createTable"),
            (
                "POST",
                "/v1/documentsdb/:databaseId/collections",
                "createDocumentsDBCollection",
                "documentsDB",
                "createCollection",
            ),
            (
                "POST",
                "/v1/vectorsdb/:databaseId/collections",
                "createVectorsDBCollection",
                "vectorsDB",
                "createCollection",
            ),
            ("POST", "/v1/embeddings/text", "createTextEmbeddings", "embeddings", "createTextEmbeddings"),
            (
                "DELETE",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/:key",
                "deleteAttribute",
                "databases",
                "deleteAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/boolean",
                "createBooleanAttribute",
                "databases",
                "createBooleanAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/boolean/:key",
                "updateBooleanAttribute",
                "databases",
                "updateBooleanAttribute",
            ),
            (
                "DELETE",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/:key",
                "deleteColumn",
                "tablesDB",
                "deleteColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/boolean",
                "createBooleanColumn",
                "tablesDB",
                "createBooleanColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/boolean/:key",
                "updateBooleanColumn",
                "tablesDB",
                "updateBooleanColumn",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/email",
                "createEmailAttribute",
                "databases",
                "createEmailAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/ip",
                "createIpAttribute",
                "databases",
                "createIpAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/url",
                "createUrlAttribute",
                "databases",
                "createUrlAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/email/:key",
                "updateEmailAttribute",
                "databases",
                "updateEmailAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/ip/:key",
                "updateIpAttribute",
                "databases",
                "updateIpAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/url/:key",
                "updateUrlAttribute",
                "databases",
                "updateUrlAttribute",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/email",
                "createEmailColumn",
                "tablesDB",
                "createEmailColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/ip",
                "createIpColumn",
                "tablesDB",
                "createIpColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/url",
                "createUrlColumn",
                "tablesDB",
                "createUrlColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/email/:key",
                "updateEmailColumn",
                "tablesDB",
                "updateEmailColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/ip/:key",
                "updateIpColumn",
                "tablesDB",
                "updateIpColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/url/:key",
                "updateUrlColumn",
                "tablesDB",
                "updateUrlColumn",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/datetime",
                "createDatetimeAttribute",
                "databases",
                "createDatetimeAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/datetime/:key",
                "updateDatetimeAttribute",
                "databases",
                "updateDatetimeAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/enum",
                "createEnumAttribute",
                "databases",
                "createEnumAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/enum/:key",
                "updateEnumAttribute",
                "databases",
                "updateEnumAttribute",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/datetime",
                "createDatetimeColumn",
                "tablesDB",
                "createDatetimeColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/datetime/:key",
                "updateDatetimeColumn",
                "tablesDB",
                "updateDatetimeColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/enum",
                "createEnumColumn",
                "tablesDB",
                "createEnumColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/enum/:key",
                "updateEnumColumn",
                "tablesDB",
                "updateEnumColumn",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/float",
                "createFloatAttribute",
                "databases",
                "createFloatAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/float/:key",
                "updateFloatAttribute",
                "databases",
                "updateFloatAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/integer",
                "createIntegerAttribute",
                "databases",
                "createIntegerAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/integer/:key",
                "updateIntegerAttribute",
                "databases",
                "updateIntegerAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/bigint",
                "createBigIntAttribute",
                "databases",
                "createBigIntAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/bigint/:key",
                "updateBigIntAttribute",
                "databases",
                "updateBigIntAttribute",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/float",
                "createFloatColumn",
                "tablesDB",
                "createFloatColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/float/:key",
                "updateFloatColumn",
                "tablesDB",
                "updateFloatColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/integer",
                "createIntegerColumn",
                "tablesDB",
                "createIntegerColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/integer/:key",
                "updateIntegerColumn",
                "tablesDB",
                "updateIntegerColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/bigint",
                "createBigIntColumn",
                "tablesDB",
                "createBigIntColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/bigint/:key",
                "updateBigIntColumn",
                "tablesDB",
                "updateBigIntColumn",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/string",
                "createStringAttribute",
                "databases",
                "createStringAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/string/:key",
                "updateStringAttribute",
                "databases",
                "updateStringAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/varchar",
                "createVarcharAttribute",
                "databases",
                "createVarcharAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/varchar/:key",
                "updateVarcharAttribute",
                "databases",
                "updateVarcharAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/text",
                "createTextAttribute",
                "databases",
                "createTextAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/text/:key",
                "updateTextAttribute",
                "databases",
                "updateTextAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/mediumtext",
                "createMediumtextAttribute",
                "databases",
                "createMediumtextAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/mediumtext/:key",
                "updateMediumtextAttribute",
                "databases",
                "updateMediumtextAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/longtext",
                "createLongtextAttribute",
                "databases",
                "createLongtextAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/longtext/:key",
                "updateLongtextAttribute",
                "databases",
                "updateLongtextAttribute",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/string",
                "createStringColumn",
                "tablesDB",
                "createStringColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/string/:key",
                "updateStringColumn",
                "tablesDB",
                "updateStringColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/varchar",
                "createVarcharColumn",
                "tablesDB",
                "createVarcharColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/varchar/:key",
                "updateVarcharColumn",
                "tablesDB",
                "updateVarcharColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/text",
                "createTextColumn",
                "tablesDB",
                "createTextColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/text/:key",
                "updateTextColumn",
                "tablesDB",
                "updateTextColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/mediumtext",
                "createMediumtextColumn",
                "tablesDB",
                "createMediumtextColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/mediumtext/:key",
                "updateMediumtextColumn",
                "tablesDB",
                "updateMediumtextColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/longtext",
                "createLongtextColumn",
                "tablesDB",
                "createLongtextColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/longtext/:key",
                "updateLongtextColumn",
                "tablesDB",
                "updateLongtextColumn",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/line",
                "createLineAttribute",
                "databases",
                "createLineAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/line/:key",
                "updateLineAttribute",
                "databases",
                "updateLineAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/point",
                "createPointAttribute",
                "databases",
                "createPointAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/point/:key",
                "updatePointAttribute",
                "databases",
                "updatePointAttribute",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/polygon",
                "createPolygonAttribute",
                "databases",
                "createPolygonAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/polygon/:key",
                "updatePolygonAttribute",
                "databases",
                "updatePolygonAttribute",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/line",
                "createLineColumn",
                "tablesDB",
                "createLineColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/line/:key",
                "updateLineColumn",
                "tablesDB",
                "updateLineColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/point",
                "createPointColumn",
                "tablesDB",
                "createPointColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/point/:key",
                "updatePointColumn",
                "tablesDB",
                "updatePointColumn",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/polygon",
                "createPolygonColumn",
                "tablesDB",
                "createPolygonColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/polygon/:key",
                "updatePolygonColumn",
                "tablesDB",
                "updatePolygonColumn",
            ),
            (
                "POST",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/relationship",
                "createRelationshipAttribute",
                "databases",
                "createRelationshipAttribute",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/attributes/relationship/:key",
                "updateRelationshipAttribute",
                "databases",
                "updateRelationshipAttribute",
            ),
            (
                "POST",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/relationship",
                "createRelationshipColumn",
                "tablesDB",
                "createRelationshipColumn",
            ),
            (
                "PATCH",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/relationship/:key",
                "updateRelationshipColumn",
                "tablesDB",
                "updateRelationshipColumn",
            ),
            (
                "PATCH",
                "/v1/databases/:databaseId/collections/:collectionId/documents",
                "updateDocuments",
                "databases",
                "updateDocuments",
            ),
            (
                "PUT",
                "/v1/databases/:databaseId/collections/:collectionId/documents",
                "upsertDocuments",
                "databases",
                "upsertDocuments",
            ),
            (
                "DELETE",
                "/v1/databases/:databaseId/collections/:collectionId/documents",
                "deleteDocuments",
                "databases",
                "deleteDocuments",
            ),
            ("PATCH", "/v1/tablesdb/:databaseId/tables/:tableId/rows", "updateRows", "tablesDB", "updateRows"),
            ("PUT", "/v1/tablesdb/:databaseId/tables/:tableId/rows", "upsertRows", "tablesDB", "upsertRows"),
            ("DELETE", "/v1/tablesdb/:databaseId/tables/:tableId/rows", "deleteRows", "tablesDB", "deleteRows"),
            (
                "GET",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "getDocumentsDBDocument",
                "documentsDB",
                "getDocument",
            ),
            (
                "GET",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
                "listDocumentsDBDocuments",
                "documentsDB",
                "listDocuments",
            ),
            (
                "POST",
                "/v1/documentsdb/:databaseId/collections/:collectionId/documents/query",
                "createDocumentsDBDocumentsQuery",
                "documentsDB",
                "createQuery",
            ),
            (
                "GET",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents/:documentId",
                "getVectorsDBDocument",
                "vectorsDB",
                "getDocument",
            ),
            (
                "GET",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents",
                "listVectorsDBDocuments",
                "vectorsDB",
                "listDocuments",
            ),
            (
                "POST",
                "/v1/vectorsdb/:databaseId/collections/:collectionId/documents/query",
                "createVectorsDBDocumentsQuery",
                "vectorsDB",
                "createQuery",
            ),
        ];
        assert_eq!(routes, expected);
    }

    #[test]
    fn every_route_is_of_the_database_group_and_only_writes_run_dry() {
        for route in Databases.routes() {
            let post_query = route.sdk_method() == "createQuery";
            let write = route.method().as_str() != "GET" && !post_query;
            let transaction = route.groups().contains(&Group::Transactions);
            assert_eq!(route.groups()[..2], [Group::Api, Group::Database], "{}", route.path());
            let embeddings = route.namespace() == "embeddings";
            let resource_type = if embeddings { "embeddingsText" } else { "databases" };
            assert_eq!(route.labels().resource_type, Some(resource_type), "{}", route.path());
            let database_write = matches!(
                (route.method().as_str(), route.path()),
                ("POST", "/v1/databases" | "/v1/tablesdb")
                    | ("PUT" | "DELETE", "/v1/databases/:databaseId" | "/v1/tablesdb/:databaseId")
            );
            let container_write = matches!(
                (route.method().as_str(), route.path()),
                ("POST", "/v1/databases/:databaseId/collections")
                    | ("PUT", "/v1/databases/:databaseId/collections/:collectionId")
                    | ("POST", "/v1/tablesdb/:databaseId/tables")
                    | ("PUT", "/v1/tablesdb/:databaseId/tables/:tableId")
                    | ("DELETE", "/v1/databases/:databaseId/collections/:collectionId")
                    | ("DELETE", "/v1/tablesdb/:databaseId/tables/:tableId")
            );
            let index_write = matches!(
                (route.method().as_str(), route.path()),
                (
                    "POST",
                    "/v1/databases/:databaseId/collections/:collectionId/indexes"
                        | "/v1/tablesdb/:databaseId/tables/:tableId/indexes"
                ) | (
                    "DELETE",
                    "/v1/databases/:databaseId/collections/:collectionId/indexes/:key"
                        | "/v1/tablesdb/:databaseId/tables/:tableId/indexes/:key"
                )
            );
            let field = [
                "/v1/databases/:databaseId/collections/:collectionId/attributes/",
                "/v1/tablesdb/:databaseId/tables/:tableId/columns/",
            ]
            .iter()
            .find_map(|fields| route.path().strip_prefix(fields));
            let field_write = match route.method().as_str() {
                "POST" => field.is_some_and(|kind| !kind.contains('/')),
                "PATCH" => field.and_then(|kind| kind.strip_suffix("/:key")).is_some_and(|kind| !kind.contains('/')),
                "DELETE" => field == Some(":key"),
                _ => false,
            };
            let schema_write = database_write || container_write || field_write || index_write;
            let bulk_write = matches!(route.method().as_str(), "PUT" | "PATCH" | "DELETE")
                && matches!(
                    route.path(),
                    "/v1/databases/:databaseId/collections/:collectionId/documents"
                        | "/v1/tablesdb/:databaseId/tables/:tableId/rows"
                );
            let dry_run = write && route.is_rust() && !schema_write && !bulk_write;
            assert_eq!(route.labels().dry_run, dry_run, "{}", route.path());
            // PHP audits no write of a transaction.
            assert_eq!(route.audit().is_some(), write && !transaction, "{}", route.path());
            assert_eq!(
                !route.labels().abuse.is_empty(),
                (write || post_query)
                    && !schema_write
                    && (route.is_rust()
                        || transaction
                        || post_query
                        || embeddings
                        || route.scopes().contains(&"documents.write")
                        || route.scopes().iter().any(|scope| scope.ends_with(".documents.write"))),
                "{}",
                route.path()
            );
        }
    }
}
