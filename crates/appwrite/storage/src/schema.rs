//! Collection and document attribute names for Storage (`buckets`, `bucket_<sequence>`, `cache`).

/// Collection holding bucket documents.
pub(crate) const BUCKETS: &str = "buckets";

/// Collection holding preview response-cache records.
pub(crate) const CACHE: &str = "cache";

/// Collection holding a bucket's files (`bucket_<sequence>`).
pub(crate) fn bucket_collection(sequence: &str) -> String {
    format!("bucket_{sequence}")
}

/// Bucket document attributes.
pub(crate) mod bucket {
    pub(crate) const NAME: &str = "name";
    pub(crate) const DESCRIPTION: &str = "description";
    pub(crate) const ENABLED: &str = "enabled";
    pub(crate) const FILE_SECURITY: &str = "fileSecurity";
    pub(crate) const MAXIMUM_FILE_SIZE: &str = "maximumFileSize";
    pub(crate) const ALLOWED_FILE_EXTENSIONS: &str = "allowedFileExtensions";
    pub(crate) const COMPRESSION: &str = "compression";
    pub(crate) const ENCRYPTION: &str = "encryption";
    pub(crate) const ANTIVIRUS: &str = "antivirus";
    pub(crate) const TRANSFORMATIONS: &str = "transformations";
    pub(crate) const STRIP_METADATA: &str = "stripMetadata";
    pub(crate) const TOTAL_SIZE: &str = "totalSize";
    pub(crate) const SEARCH: &str = "search";
}

/// File document attributes.
pub(crate) mod file {
    pub(crate) const BUCKET_ID: &str = "bucketId";
    pub(crate) const BUCKET_INTERNAL_ID: &str = "bucketInternalId";
    pub(crate) const NAME: &str = "name";
    pub(crate) const FOLDER: &str = "folder";
    pub(crate) const PATH: &str = "path";
    pub(crate) const SIGNATURE: &str = "signature";
    pub(crate) const MIME_TYPE: &str = "mimeType";
    pub(crate) const SIZE_ORIGINAL: &str = "sizeOriginal";
    pub(crate) const SIZE_ACTUAL: &str = "sizeActual";
    pub(crate) const ALGORITHM: &str = "algorithm";
    pub(crate) const COMMENT: &str = "comment";
    pub(crate) const CHUNKS_TOTAL: &str = "chunksTotal";
    pub(crate) const CHUNKS_UPLOADED: &str = "chunksUploaded";
    pub(crate) const OPENSSL_VERSION: &str = "openSSLVersion";
    pub(crate) const OPENSSL_CIPHER: &str = "openSSLCipher";
    pub(crate) const OPENSSL_TAG: &str = "openSSLTag";
    pub(crate) const OPENSSL_IV: &str = "openSSLIV";
    pub(crate) const SEARCH: &str = "search";
    pub(crate) const METADATA: &str = "metadata";
    pub(crate) const TRANSFORMED_AT: &str = "transformedAt";
}

/// Response-cache log attributes.
pub(crate) mod cache {
    pub(crate) const RESOURCE: &str = "resource";
    pub(crate) const RESOURCE_TYPE: &str = "resourceType";
    pub(crate) const MIME_TYPE: &str = "mimeType";
    pub(crate) const ACCESSED_AT: &str = "accessedAt";
}
