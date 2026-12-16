//! Files (`Http/Buckets/Files`).

pub mod contents;
pub mod download;
pub mod get;
pub mod list;
pub mod preview;
pub mod view;

use std::future::Future;

use utopia_database::validator::authorization::Input;
use utopia_database::{Database, PermissionType, Value};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

/// The bucket of a file read, as `Files/Get.php` and `Files/XList.php` check
/// it before they read a file.
pub(crate) struct Bucket {
    /// `bucket_<sequence>`: the collection of the bucket's files.
    pub collection: String,
    /// Whether the caller may read the bucket (`$valid`): then its files are
    /// read without authorization. Otherwise file security is on, and each
    /// file's own permissions decide.
    readable: bool,
}

impl Bucket {
    /// The bucket `bucket_id` (`getDocument('buckets', $bucketId)` without
    /// authorization), refused as not found when it is missing or disabled
    /// for a caller that is neither a key nor privileged, and as
    /// `user_unauthorized` when the caller may not read it and file security
    /// is off.
    pub async fn find(context: &Context, db: &Database, bucket_id: &str) -> Result<Bucket> {
        let bucket = db.authorization().skip(db.get_document("buckets", bucket_id, Vec::new(), false)).await?;
        let enabled = bucket.get("enabled").is_some_and(Value::truthy);
        if bucket.is_empty() || (!enabled && !context.is_key() && !context.is_privileged()) {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        appwrite_core::platform::remember(&context.project.id, "buckets", &bucket);
        let file_security = bucket.get("fileSecurity").is_some_and(Value::truthy);
        let read = bucket.permissions_by_type(PermissionType::Read).unwrap_or_default();
        let readable = context.authorization.is_valid(&Input::new(PermissionType::Read, read));
        if !file_security && !readable {
            return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
        }
        Ok(Bucket { collection: format!("bucket_{}", sequence_text(&bucket)), readable })
    }

    /// `read`, without authorization when the caller may read the bucket
    /// (`$authorization->skip(...)`), else as the caller.
    pub async fn read<F: Future>(&self, db: &Database, read: F) -> F::Output {
        if self.readable { db.authorization().skip(read).await } else { read.await }
    }
}
