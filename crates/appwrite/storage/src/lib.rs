//! The Storage service (`src/Appwrite/Platform/Modules/Storage`).
//!
//! Its metadata reads (the buckets, a bucket, a bucket's files and a file)
//! and a file's contents as a download or a view. Every route keeps the PHP
//! contract: path, parameters and validators (in declaration order), groups,
//! scopes, labels, status codes, headers and response models. A file read
//! checks the bucket as PHP does: disabled buckets are not found but for a
//! key or a privileged user, and the bucket's read permission, or each
//! file's under file security, decides what is read; a download or view
//! also takes a resource token (`?token=`) for the file.
//!
//! The preview serves cached previews and renders a resize; every other transformation is
//! refused to PHP ([`unported`]). The writes and push stay on PHP.

use appwrite_core::platform::{Group, Labels, Module, Route};
use utopia_http::Method;

/// The Storage module.
pub struct Storage;

const GROUPS: &[Group] = &[Group::Api, Group::Storage];
const BUCKETS_READ: &[&str] = &["buckets.read"];
const FILES_READ: &[&str] = &["files.read"];

/// `resourceType` = `RESOURCE_TYPE_BUCKETS`; the bucket and file reads start while the request
/// is authenticated ([`read_ahead`]).
const LABELS: Labels =
    Labels { resource_type: Some("buckets"), read_ahead: Some(read_ahead::read_ahead), ..Labels::NONE };

/// A Storage route: `METHOD "path"`, then its labels by name (`usage`:
/// `usage.resource`, empty for none). No Storage read has an alias, an
/// event, an audit or (but the preview) an abuse limit.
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

mod device;
mod http;
mod mimes;
mod model;
mod read_ahead;
mod response_cache;
pub mod unported;

pub use device::{Credentials, Settings, UPLOADS};
pub use http::buckets::files::contents::{DIGEST_HEADER, DIGEST_REQUEST_HEADER, LENGTH_HEADER};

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
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/download", "getFileDownload", "getFileDownload"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/view", "getFileView", "getFileView"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/preview", "getFilePreview", "getFilePreview"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` and `storage` groups, carries
    /// `resourceType` = `buckets` and names no event, audit, alias or cache
    /// label (the preview keeps its own response cache).
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Storage.routes() {
            assert_eq!(route.groups, [Group::Api, Group::Storage], "{}", route.path);
            assert_eq!(route.namespace, "storage", "{}", route.path);
            assert_eq!(route.labels.resource_type, Some("buckets"), "{}", route.path);
            assert!(route.event.is_none() && route.audit.is_none(), "{}", route.path);
            assert!(route.aliases.is_empty(), "{}", route.path);
            assert!(!route.labels.dry_run && !route.labels.cache, "{}", route.path);
            // Only the preview has an abuse limit; it keeps its response cache itself.
            assert_eq!(route.labels.abuse.is_empty(), route.name != "getFilePreview", "{}", route.path);
        }
    }
}
