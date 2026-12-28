pub mod create;
pub mod list;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::validator::authorization::Input;
use utopia_database::{Database, Document, PermissionType};

struct File {
    bucket: Document,
    file: Document,
    security: bool,
}

impl File {
    async fn load(ctx: &ActionContext<'_>, db: &Database, bucket_id: &str, file_id: &str) -> Result<Self> {
        let auth = db.authorization();
        let bucket = auth.skip(db.get_document("buckets", bucket_id, Vec::new(), false)).await?;
        if bucket.is_empty()
            || (!bucket.boolean("enabled").unwrap_or_default() && !ctx.is_key() && !ctx.is_privileged())
        {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        let read = bucket.roles(PermissionType::Read)?;
        if !auth.is_valid(&Input::new(PermissionType::Read, read)) {
            return Err(Error::with_message(ErrorType::UserUnauthorized, auth.description()));
        }
        let security = bucket.boolean("fileSecurity").unwrap_or_default();
        let collection = format!("bucket_{}", bucket.sequence_text());
        let fetch = db.get_document(&collection, file_id, Vec::new(), false);
        let file = if security { fetch.await? } else { auth.skip(fetch).await? };
        if file.is_empty() {
            return Err(Error::new(ErrorType::StorageFileNotFound));
        }
        Ok(Self { bucket, file, security })
    }

    fn internal_id(&self) -> String {
        format!("{}:{}", self.bucket.sequence_text(), self.file.sequence_text())
    }

    fn require_update(&self, db: &Database) -> Result<()> {
        let auth = db.authorization();
        let allowed = |row: &Document| -> Result<bool> {
            Ok(auth.is_valid(&Input::new(PermissionType::Update, row.roles(PermissionType::Update)?)))
        };
        if allowed(&self.bucket)? || (self.security && allowed(&self.file)?) {
            return Ok(());
        }
        Err(Error::new(ErrorType::UserUnauthorized))
    }
}
