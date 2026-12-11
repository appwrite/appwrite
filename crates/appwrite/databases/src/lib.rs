//! The Databases module (`src/Appwrite/Platform/Modules/Databases`): the document reads and the
//! single document writes (create, update, delete) of the legacy Databases API
//! (`/v1/databases`) and their TablesDB names (`/v1/tablesdb`).
//!
//! PHP serves both APIs with the same actions: each TablesDB action extends the legacy one and
//! only renames (`rows`, `tableId`, `rowId`), so each pair here is one implementation called
//! with its [`Api`]. Every route keeps the PHP contract: path, parameters and validators (in
//! declaration order), scopes, labels, errors, the response model and the usage it records.
//! What PHP serves that this port does not is refused as not implemented, naming one of
//! [`unported::Unported`]'s reasons.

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
        $crate::Route {
            method: $crate::Method::$method,
            path: $path,
            aliases: &[],
            name: $name,
            namespace: $namespace,
            sdk_method: $sdk,
            scopes: $scopes,
            event: None,
            audit: None,
            groups: $crate::GROUPS,
            labels: $crate::Labels { usage_resource: $usage, ..$crate::LABELS },
            action: appwrite_core::action!($action),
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
        $crate::Route {
            method: $crate::Method::$method,
            path: $path,
            aliases: &[],
            name: $name,
            namespace: $namespace,
            sdk_method: $sdk,
            scopes: $scopes,
            event: $event,
            audit: Some(appwrite_core::platform::Audit { event: $audit_event, resource: $audit_resource }),
            groups: $crate::GROUPS,
            labels: $crate::Labels { usage_resource: $usage, abuse: $abuse, dry_run: true, ..$crate::LABELS },
            action: appwrite_core::action!($action),
        }
    };
}

mod api;
mod http;
pub mod list_cache;
mod metadata;
mod model;
mod read_ahead;
pub mod unported;
mod write;

pub use api::Api;

/// Each value of `array`, mutably, in order (`foreach ($array as &$value)`).
pub(crate) fn each_mut<X: php_std::Extension>(
    array: &mut php_std::Array<X>,
    mut f: impl FnMut(&mut php_std::Value<X>),
) {
    let keys: Vec<php_std::types::ArrayKey> = array.keys().map(|key| key.to_owned()).collect();
    for key in keys {
        if let Some(value) = array.get_mut(&key) {
            f(value);
        }
    }
}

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
        ];
        assert_eq!(routes, expected);
    }

    #[test]
    fn every_route_is_of_the_database_group_and_only_writes_run_dry() {
        for route in Databases.routes() {
            let write = route.method.as_str() != "GET";
            assert_eq!(route.groups, [Group::Api, Group::Database], "{}", route.path);
            assert_eq!(route.labels.resource_type, Some("databases"), "{}", route.path);
            assert_eq!(route.labels.dry_run, write, "{}", route.path);
            assert_eq!(route.audit.is_some(), write, "{}", route.path);
            assert_eq!(!route.labels.abuse.is_empty(), write, "{}", route.path);
        }
    }
}
