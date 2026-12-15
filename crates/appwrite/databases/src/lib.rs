//! The Databases module (`src/Appwrite/Platform/Modules/Databases`): the document reads, the
//! single document writes (create, update, delete), made or staged in a transaction, and the
//! transactions (create, get, delete) of the legacy Databases API (`/v1/databases`) and their
//! TablesDB names (`/v1/tablesdb`).
//!
//! PHP serves both APIs with the same actions: each TablesDB action extends the legacy one and
//! only renames (`rows`, `tableId`, `rowId`), so each pair here is one implementation called
//! with its [`Api`]. Every route keeps the PHP contract: path, parameters and validators (in
//! declaration order), scopes, labels, errors, the response model and the usage it records.
//! What PHP serves that this port does not is refused as not implemented, naming one of
//! [`unported::Unported`]'s reasons.
#![forbid(unsafe_code)]

use appwrite_core::platform::{Group, Labels, Module, Route};
use utopia_http::Method;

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

/// A Databases route: `METHOD "path"`, its SDK namespace, then its labels by name (`usage`:
/// `usage.resource`).
macro_rules! route {
    (
        $method:ident $path:literal,
        namespace: $namespace:literal,
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        usage: $usage:literal,
        action: $action:path
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: $namespace,
            name: $name,
            sdk: $sdk,
            scopes: $scopes,
            groups: $crate::GROUPS,
            labels: $crate::Labels { usage_resource: $usage, ..$crate::LABELS },
            action: $action,
        }
    };
    // A write: its event (`None` for one the action sets), audit and rate limits, which a shadow
    // process may run as a dry run (`appwrite_core::shadow`).
    (
        $method:ident $path:literal,
        namespace: $namespace:literal,
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        event: $event:expr,
        audit: ($audit_event:literal, $audit_resource:literal),
        abuse: $abuse:expr,
        usage: $usage:literal,
        action: $action:path
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: $namespace,
            name: $name,
            sdk: $sdk,
            scopes: $scopes,
            event: $event,
            audit: Some(appwrite_core::platform::Audit { event: $audit_event, resource: $audit_resource }),
            groups: $crate::GROUPS,
            labels: $crate::Labels { usage_resource: $usage, abuse: $abuse, dry_run: true, ..$crate::LABELS },
            action: $action,
        }
    };
}

mod api;
mod http;
pub mod list_cache;
mod metadata;
mod model;
mod read_ahead;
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
            .map(|route| (route.method.as_str(), route.path, route.name, route.namespace, route.sdk_method))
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
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/rows", "listRows", "tablesDB", "listRows"),
            ("GET", "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId", "getRow", "tablesDB", "getRow"),
            ("POST", "/v1/tablesdb/:databaseId/tables/:tableId/rows", "createRow", "tablesDB", "createRow"),
            ("PATCH", "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId", "updateRow", "tablesDB", "updateRow"),
            ("DELETE", "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId", "deleteRow", "tablesDB", "deleteRow"),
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
        ];
        assert_eq!(routes, expected);
    }

    #[test]
    fn every_route_is_of_the_database_group_and_only_writes_run_dry() {
        for route in Databases.routes() {
            let write = route.method.as_str() != "GET";
            let transaction = route.groups.contains(&Group::Transactions);
            assert_eq!(route.groups[..2], [Group::Api, Group::Database], "{}", route.path);
            assert_eq!(route.labels.resource_type, Some("databases"), "{}", route.path);
            assert_eq!(route.labels.dry_run, write, "{}", route.path);
            // PHP audits no write of a transaction.
            assert_eq!(route.audit.is_some(), write && !transaction, "{}", route.path);
            assert_eq!(!route.labels.abuse.is_empty(), write, "{}", route.path);
        }
    }
}
