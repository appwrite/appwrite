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
//! All bucket, file, download, view and preview routes are served directly here.

use appwrite_core::platform::{Group, Labels, Limit, Module, Part, Route};
use utopia_http::Method;

/// The Storage module.
pub struct Storage;

const GROUPS: &[Group] = &[Group::Api, Group::Storage];
const BUCKETS_READ: &[&str] = &["buckets.read"];
const BUCKETS_WRITE: &[&str] = &["buckets.write"];
const FILES_READ: &[&str] = &["files.read"];
const FILES_WRITE: &[&str] = &["files.write"];

/// `[Limit::attempts(['ip', 'method', 'url', 'userId', 'chunkId'], APP_LIMIT_WRITE_RATE_DEFAULT,
/// seconds: APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT)]`: file creation.
const CREATE_LIMITS: &[Limit] =
    &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId, Part::ChunkId], 60, 60)];

/// `[Limit::attempts(['ip', 'method', 'url', 'userId'], APP_LIMIT_WRITE_RATE_DEFAULT,
/// seconds: APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT)]`: file updates and deletes.
const WRITE_LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId], 60, 60)];

/// `resourceType` = `RESOURCE_TYPE_BUCKETS`; the bucket and file reads start while the request
/// is authenticated ([`read_ahead`]).
const LABELS: Labels =
    Labels { resource_type: Some("buckets"), read_ahead: Some(read_ahead::read_ahead), ..Labels::NONE };

/// A Storage route: `METHOD "path"`, then its labels by name (`usage`:
/// `usage.resource`, empty for none; optional `event`, `audit`, `abuse`).
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        scopes: $scopes:expr,
        $(event: $event:expr,)?
        $(audit: ($audit_event:literal, $audit_resource:literal),)?
        $(abuse: $abuse:expr,)?
        usage: $usage:literal,
        contract: $contract:expr,
        action: $action:path
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: "storage",
            name: $name,
            sdk: $name,
            scopes: $scopes,
            $(event: $event,)?
            $(audit: Some(appwrite_core::platform::Audit { event: $audit_event, resource: $audit_resource }),)?
            groups: $crate::GROUPS,
            labels: $crate::Labels {
                contract: Some(&$contract),
                usage_resource: $usage,
                $(abuse: $abuse,)?
                ..$crate::LABELS
            },
            action: $action,
        }
    };
}

mod admission;
mod contract;
mod encryption;
pub mod formats;
mod http;
pub mod mimes;
pub mod model;
mod read_ahead;
pub mod response_cache;
pub mod schema;

pub use appwrite_core::device::{self, Credentials, Settings, UPLOADS};
pub use http::buckets::create::files_collection;
pub use http::buckets::files::contents::{
    Contents, DIGEST_HEADER, DIGEST_REQUEST_HEADER, LENGTH_HEADER, MAX_OUTPUT_CHUNK_SIZE, READ_BUFFER, disposition,
    original, plain, read, stage,
};
pub use http::buckets::files::preview::{OUTPUTS, limits};
pub use http::buckets::files::upload::metadata::{apply_device_metadata, md5_hex, to_device_metadata};
pub use http::buckets::files::upload::{Folder, UnrestrictedFilename, insert_bucket_after_root, path_extension};
pub use http::buckets::max_file_size_limit;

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

    /// `Modules/Storage/Services/Http.php`: the ported routes, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Storage.routes();
        let routes: Vec<(&str, &str, &str, &str)> = routes
            .iter()
            .map(|route| (route.method().as_str(), route.path(), route.name(), route.sdk_method()))
            .collect();
        let expected = [
            ("POST", "/v1/storage/buckets", "createBucket", "createBucket"),
            ("GET", "/v1/storage/buckets/:bucketId", "getBucket", "getBucket"),
            ("GET", "/v1/storage/buckets", "listBuckets", "listBuckets"),
            ("PUT", "/v1/storage/buckets/:bucketId", "updateBucket", "updateBucket"),
            ("DELETE", "/v1/storage/buckets/:bucketId", "deleteBucket", "deleteBucket"),
            ("POST", "/v1/storage/buckets/:bucketId/files", "createFile", "createFile"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId", "getFile", "getFile"),
            ("GET", "/v1/storage/buckets/:bucketId/files", "listFiles", "listFiles"),
            ("PUT", "/v1/storage/buckets/:bucketId/files/:fileId", "updateFile", "updateFile"),
            ("DELETE", "/v1/storage/buckets/:bucketId/files/:fileId", "deleteFile", "deleteFile"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/download", "getFileDownload", "getFileDownload"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/view", "getFileView", "getFileView"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/preview", "getFilePreview", "getFilePreview"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` and `storage` groups, carries
    /// `resourceType` = `buckets`, and sets events/audits/abuse only where PHP does.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Storage.routes() {
            assert_eq!(route.groups(), [Group::Api, Group::Storage], "{}", route.path());
            assert_eq!(route.namespace(), "storage", "{}", route.path());
            assert_eq!(route.labels().resource_type, Some("buckets"), "{}", route.path());
            let is_file_write = matches!(route.name(), "createFile" | "updateFile" | "deleteFile");
            let is_write = is_file_write || matches!(route.name(), "createBucket" | "updateBucket" | "deleteBucket");
            assert_eq!(route.event().is_some(), is_write, "{}", route.name());
            assert_eq!(route.audit().is_some(), is_write, "{}", route.name());
            assert!(route.aliases().is_empty(), "{}", route.path());
            assert!(!route.labels().dry_run && !route.labels().cache, "{}", route.path());
            let has_abuse = is_file_write || route.name() == "getFilePreview";
            assert_eq!(!route.labels().abuse.is_empty(), has_abuse, "{}", route.name());
        }
    }
}
