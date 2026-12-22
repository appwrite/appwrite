//! Collection and document attribute names for Storage (`buckets`, `bucket_<sequence>`, `cache`).

/// Collection holding bucket documents.
pub const BUCKETS: &str = "buckets";

/// Collection holding preview response-cache records.
pub(crate) const CACHE: &str = "cache";

/// Collection holding a bucket's files (`bucket_<sequence>`).
pub fn bucket_collection(sequence: &str) -> String {
    format!("bucket_{sequence}")
}

/// Bucket document attributes.
pub mod bucket {
    pub const NAME: &str = "name";
    pub const DESCRIPTION: &str = "description";
    pub const ENABLED: &str = "enabled";
    pub const FILE_SECURITY: &str = "fileSecurity";
    pub const MAXIMUM_FILE_SIZE: &str = "maximumFileSize";
    pub const ALLOWED_FILE_EXTENSIONS: &str = "allowedFileExtensions";
    pub const COMPRESSION: &str = "compression";
    pub const ENCRYPTION: &str = "encryption";
    pub const ANTIVIRUS: &str = "antivirus";
    pub const TRANSFORMATIONS: &str = "transformations";
    pub const STRIP_METADATA: &str = "stripMetadata";
    pub const TOTAL_SIZE: &str = "totalSize";
    pub const SEARCH: &str = "search";
}

/// File document attributes.
pub mod file {
    pub const BUCKET_ID: &str = "bucketId";
    pub const BUCKET_INTERNAL_ID: &str = "bucketInternalId";
    pub const NAME: &str = "name";
    pub const FOLDER: &str = "folder";
    pub const PATH: &str = "path";
    pub const SIGNATURE: &str = "signature";
    pub const MIME_TYPE: &str = "mimeType";
    pub const SIZE_ORIGINAL: &str = "sizeOriginal";
    pub const SIZE_ACTUAL: &str = "sizeActual";
    pub const ALGORITHM: &str = "algorithm";
    pub const COMMENT: &str = "comment";
    pub const CHUNKS_TOTAL: &str = "chunksTotal";
    pub const CHUNKS_UPLOADED: &str = "chunksUploaded";
    pub const OPENSSL_VERSION: &str = "openSSLVersion";
    pub const OPENSSL_CIPHER: &str = "openSSLCipher";
    pub const OPENSSL_TAG: &str = "openSSLTag";
    pub const OPENSSL_IV: &str = "openSSLIV";
    pub const SEARCH: &str = "search";
    pub const METADATA: &str = "metadata";
    pub const TRANSFORMED_AT: &str = "transformedAt";
}

/// Response-cache log attributes.
pub(crate) mod cache {
    pub(crate) const RESOURCE: &str = "resource";
    pub(crate) const RESOURCE_TYPE: &str = "resourceType";
    pub(crate) const MIME_TYPE: &str = "mimeType";
    pub(crate) const ACCESSED_AT: &str = "accessedAt";
}
