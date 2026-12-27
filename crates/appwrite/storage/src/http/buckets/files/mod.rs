//! Files (`Http/Buckets/Files`).

pub mod contents;
pub mod create;
pub mod delete;
pub mod download;
pub mod get;
pub mod list;
pub mod preview;
pub mod update;
pub mod upload;
pub mod view;

use std::future::Future;

use utopia_database::validator::authorization::Input;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Permission, PermissionType, Role, Value};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::event::BucketContext;
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use crate::schema::{self, bucket as bucket_attr};

/// What `Permission::aggregate()` expands `write` into on files (`Files/{Create,Update}.php`).
pub(super) const AGGREGATED_PERMISSIONS: [PermissionType; 3] =
    [PermissionType::Read, PermissionType::Update, PermissionType::Delete];

/// The bucket of a file operation, as `Files/{Get,XList,Update,Delete}.php` check it.
pub(crate) struct Bucket {
    /// The bucket document itself.
    pub document: Document,
    /// `bucket_<sequence>`: the collection of the bucket's files.
    pub collection: String,
    /// Whether `fileSecurity` is enabled on the bucket.
    pub file_security: bool,
    /// Whether the caller holds the requested permission on the bucket (`$valid`): then its
    /// files are accessed without authorization. Otherwise file security is on, and each file's
    /// own permissions decide.
    pub allowed: bool,
}

impl Bucket {
    /// The bucket `bucket_id` (`getDocument('buckets', $bucketId)` without authorization),
    /// checked for `PermissionType::Read`.
    pub async fn find(context: &Context, db: &Database, bucket_id: &str) -> Result<Bucket> {
        Self::find_for(context, db, bucket_id, PermissionType::Read).await
    }

    /// The bucket `bucket_id`, refused as not found when missing or disabled for a caller that
    /// is neither a key nor privileged, and as `user_unauthorized` when the caller lacks
    /// `permission` on the bucket and `fileSecurity` is off.
    pub async fn find_for(
        context: &Context,
        db: &Database,
        bucket_id: &str,
        permission: PermissionType,
    ) -> Result<Bucket> {
        let bucket = db.authorization().skip(db.get_document(schema::BUCKETS, bucket_id, Vec::new(), false)).await?;
        let enabled = bucket.get(bucket_attr::ENABLED).is_some_and(Value::truthy);
        if bucket.is_empty() || (!enabled && !context.is_key() && !context.is_privileged()) {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        appwrite_core::platform::remember(&context.project.id, schema::BUCKETS, &bucket);
        let file_security = bucket.get(bucket_attr::FILE_SECURITY).is_some_and(Value::truthy);
        let perms = bucket.permissions_by_type(permission).unwrap_or_default();
        let allowed = context.authorization.is_valid(&Input::new(permission, perms));
        if !file_security && !allowed {
            return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
        }
        let collection = schema::bucket_collection(&sequence_text(&bucket));
        Ok(Bucket { document: bucket, collection, file_security, allowed })
    }

    /// Runs `operation` without authorization when the caller holds the bucket-level permission
    /// (`$authorization->skip(...)`), else as the caller (when `fileSecurity` is on and the
    /// caller lacks the bucket-level permission).
    pub async fn read<F: Future>(&self, db: &Database, operation: F) -> F::Output {
        if self.allowed { db.authorization().skip(operation).await } else { operation.await }
    }

    /// Realtime bucket context (`$queueForEvents->setContext('bucket', $bucket)`).
    pub fn event_context(&self) -> Box<BucketContext> {
        Box::new(BucketContext {
            read: self.document.permissions_by_type(PermissionType::Read).unwrap_or_default(),
            file_security: self.file_security,
        })
    }
}

/// Ensures every permission in `permissions` names a role the caller holds (skipped for keys and
/// privileged users).
pub(super) fn validate_caller_roles(context: &Context, permissions: &[String]) -> Result<()> {
    if context.is_key() || context.is_privileged() {
        return Ok(());
    }
    for kind in [PermissionType::Read, PermissionType::Create, PermissionType::Update, PermissionType::Delete] {
        for entry in permissions {
            let parsed = Permission::parse(entry)?;
            if parsed.permission() != kind {
                continue;
            }
            let role = parsed.role();
            let role = Role::new(role.name().clone(), role.identifier(), role.dimension()).to_string();
            if !context.authorization.has_role(&role) {
                let roles: Vec<String> = context.authorization.roles().iter().map(to_text).collect();
                return Err(Error::with_message(
                    ErrorType::UserUnauthorized,
                    format!("Permissions must be one of: ({})", roles.join(", ")),
                ));
            }
        }
    }
    Ok(())
}
