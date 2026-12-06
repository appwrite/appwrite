//! The Storage service (`src/Appwrite/Platform/Modules/Storage`).
//!
//! Its metadata reads: the buckets, a bucket, a bucket's files and a file.
//! Every route keeps the PHP contract: path, parameters and validators (in
//! declaration order), groups, scopes, labels, status codes and response
//! models. A file read checks the bucket as PHP does: disabled buckets are
//! not found but for a key or a privileged user, and the bucket's read
//! permission, or each file's under file security, decides what is read.
//!
//! The writes and the file contents (download, view, preview, push) stay on
//! PHP.

use appwrite_core::platform::{Group, Labels, Module, Route};
use utopia_http::Method;

/// The Storage module.
pub struct Storage;

const GROUPS: &[Group] = &[Group::Api, Group::Storage];
const BUCKETS_READ: &[&str] = &["buckets.read"];
const FILES_READ: &[&str] = &["files.read"];

/// `resourceType` = `RESOURCE_TYPE_BUCKETS`.
const LABELS: Labels = Labels { resource_type: Some("buckets"), ..Labels::NONE };

/// A Storage route: `METHOD "path"`, then its labels by name (`usage`:
/// `usage.resource`, empty for none). No Storage read has an alias, an
/// event, an audit or an abuse limit.
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        scopes: $scopes:expr,
        usage: $usage:literal,
        action: $action:path
    ) => {
        $crate::Route {
            method: $crate::Method::$method,
            path: $path,
            aliases: &[],
            name: $name,
            namespace: "storage",
            sdk_method: $name,
            scopes: $scopes,
            event: None,
            audit: None,
            groups: $crate::GROUPS,
            labels: $crate::Labels { usage_resource: $usage, ..$crate::LABELS },
            action: appwrite_core::action!($action),
        }
    };
}

mod http;
mod model;

impl Module for Storage {
    fn name(&self) -> &'static str {
        "storage"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Modules/Storage/Services/Http.php`: the reads, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Storage.routes();
        let routes: Vec<(&str, &str, &str, &str)> =
            routes.iter().map(|route| (route.method.as_str(), route.path, route.name, route.sdk_method)).collect();
        let expected = [
            ("GET", "/v1/storage/buckets/:bucketId", "getBucket", "getBucket"),
            ("GET", "/v1/storage/buckets", "listBuckets", "listBuckets"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId", "getFile", "getFile"),
            ("GET", "/v1/storage/buckets/:bucketId/files", "listFiles", "listFiles"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` and `storage` groups, carries
    /// `resourceType` = `buckets` and names no event, audit, alias, cache or
    /// abuse limit.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Storage.routes() {
            assert_eq!(route.groups, [Group::Api, Group::Storage], "{}", route.path);
            assert_eq!(route.namespace, "storage", "{}", route.path);
            assert_eq!(route.labels.resource_type, Some("buckets"), "{}", route.path);
            assert!(route.event.is_none() && route.audit.is_none(), "{}", route.path);
            assert!(route.aliases.is_empty(), "{}", route.path);
            assert!(!route.labels.dry_run && !route.labels.cache && route.labels.abuse.is_empty(), "{}", route.path);
        }
    }
}
