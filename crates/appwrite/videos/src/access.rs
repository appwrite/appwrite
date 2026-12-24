//! What `Modules/Videos/Base.php` checks before an action reads or changes a video, and the
//! conditional delete its children go through.

use utopia_database::validator::authorization::Input;
use utopia_database::value::{list, to_text};
use utopia_database::{Database, Document, Permission, PermissionType, Role, Value};

use appwrite_core::database::documents::{is_text, sequence_text};
use appwrite_core::database::filters::VIDEOS_SUBQUERIES;
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::datetime::Timestamp;

use crate::VIDEOS;

/// The permissions a video carries: `write` is an update and a delete.
pub(crate) const PERMISSIONS: [PermissionType; 3] =
    [PermissionType::Read, PermissionType::Update, PermissionType::Delete];

/// `$isAPIKey || $isPrivilegedUser`: a caller document permissions do not bind.
pub(crate) fn trusted(context: &Context) -> bool {
    context.is_key() || context.is_privileged()
}

/// `getAuthorizedVideo()`: the video `id` if the caller may read it. Its renditions and captions
/// are loaded only when `nested`: every other read neither pays for them nor fills the cache
/// entry the manifests read.
pub(crate) async fn video(context: &mut Context, id: &str, nested: bool) -> Result<Document> {
    let db = context.db()?;
    let trusted = trusted(context);
    let read = async {
        let read = db.get_document(VIDEOS, id, Vec::new(), false);
        if trusted { db.authorization().skip(read).await } else { read.await }
    };
    let video = if nested { read.await? } else { without_lists(&db, read).await? };
    if video.is_empty() {
        return Err(Error::new(ErrorType::VideoNotFound));
    }
    Ok(video)
}

/// `assertCanUpdateVideo()` and `assertCanDeleteVideo()`: a video's children carry no permissions
/// of their own, so changing one takes `action` on the video.
pub(crate) fn check(context: &Context, video: &Document, action: PermissionType) -> Result<()> {
    if trusted(context) {
        return Ok(());
    }
    let permissions = video.permissions_by_type(action).unwrap_or_default();
    if context.authorization.is_valid(&Input::new(action, permissions)) {
        return Ok(());
    }
    Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()))
}

/// A child of `video` read by its own ID, without its segments: `missing` unless it is this
/// video's.
pub(crate) async fn child(
    db: &Database,
    video: &Document,
    collection: &str,
    id: &str,
    missing: ErrorType,
) -> Result<Document> {
    let read = db.get_document(collection, id, Vec::new(), false);
    let child = db.authorization().skip(without_lists(db, read)).await?;
    if child.is_empty() || !is_text(&child, "videoInternalId", &sequence_text(video)) {
        return Err(Error::new(missing));
    }
    Ok(child)
}

/// `assertFileAccess()`: the file a video or a caption is made from. A key runs without document
/// permissions and the file's bytes are served back through the video, so the caller must hold
/// `files.read` as well as the video's scopes.
pub(crate) async fn file(context: &mut Context, bucket_id: &str, file_id: &str) -> Result<Document> {
    if !context.scopes.iter().any(|scope| scope == "files.read") {
        return Err(Error::with_message(
            ErrorType::GeneralUnauthorizedScope,
            "Video and caption source files require the files.read scope.",
        ));
    }
    let db = context.db()?;
    let bucket = db.authorization().skip(db.get_document("buckets", bucket_id, Vec::new(), false)).await?;
    if bucket.is_empty() || (!bucket.get("enabled").is_some_and(Value::truthy) && !trusted(context)) {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    let file_security = bucket.get("fileSecurity").is_some_and(Value::truthy);
    let readers = bucket.permissions_by_type(PermissionType::Read).unwrap_or_default();
    let valid = context.authorization.is_valid(&Input::new(PermissionType::Read, readers));
    if !file_security && !valid {
        return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
    }
    let collection = format!("bucket_{}", sequence_text(&bucket));
    let read = db.get_document(&collection, file_id, Vec::new(), false);
    let file = if valid { db.authorization().skip(read).await? } else { read.await? };
    if file.is_empty() {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }
    Ok(file)
}

/// Refuses permissions for a role the caller does not hold, but from a [`trusted`] caller.
pub(crate) fn check_roles(context: &Context, permissions: &[String]) -> Result<()> {
    if trusted(context) {
        return Ok(());
    }
    for entry in permissions {
        let permission = Permission::parse(entry)?;
        let role = permission.role();
        let role = Role::new(role.name().clone(), role.identifier(), role.dimension()).to_string();
        if !context.authorization.has_role(&role) {
            let roles: Vec<String> = context.authorization.roles().iter().map(to_text).collect();
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                format!("Permissions must be one of: ({})", roles.join(", ")),
            ));
        }
    }
    Ok(())
}

/// The caption or video `document` is made from `file`, of the bucket the caller named.
pub(crate) fn set_source(document: &mut Document, file: &Document, bucket_id: &str) {
    document.put("bucketId", file.get("bucketId").cloned().unwrap_or_else(|| Value::from(bucket_id)));
    document.put("bucketInternalId", file.get("bucketInternalId").cloned().unwrap_or_else(|| Value::from("")));
    document.put("fileId", Value::from(file.id()));
    document.put("fileInternalId", Value::from(sequence_text(file).as_str()));
}

/// `$dbForProject->skipFilters($callback, APP_VIDEOS_SUBQUERIES)`: what `future` reads comes
/// without the lists of its children, which it would otherwise load.
pub(crate) fn without_lists<'a, T, E>(
    db: &'a Database,
    future: impl Future<Output = std::result::Result<T, E>> + Send + 'a,
) -> impl Future<Output = std::result::Result<T, E>> + Send + 'a
where
    T: Send + 'a,
    E: Send + 'a,
{
    db.skip_filters(Some(VIDEOS_SUBQUERIES), future)
}

pub(crate) fn strings(items: &[String]) -> Value {
    list(items.iter().map(|item| Value::from(item.as_str())))
}

/// `_APP_MAINTENANCE_RETENTION_RENDITION` ago: a job that has not written since is stuck, and no
/// longer holds up a delete. The maintenance task aborts it by the same limit.
pub(crate) fn stuck_before() -> Timestamp {
    let retention = utopia_system::env("_APP_MAINTENANCE_RETENTION_RENDITION")
        .map_or(43200, |value| php_std::format::Arg::Str(value.as_bytes()).to_int());
    Timestamp::now().add_seconds(-retention)
}

/// `deleteDocumentIf()`: deletes the row while it still `matches`, under its lock, so that a
/// worker claiming its job cannot slip between the check and the delete.
pub(crate) async fn delete_if(
    db: &Database,
    collection: &str,
    id: &str,
    matches: impl Fn(&Document) -> bool + Send + Sync,
) -> Result<bool> {
    let matches = &matches;
    let delete = db.with_transaction(|| async move {
        let current = db.get_document(collection, id, Vec::new(), true).await?;
        if current.is_empty() || !matches(&current) {
            return Ok(false);
        }
        db.delete_document(collection, id).await
    });
    Ok(db.authorization().skip(without_lists(db, delete)).await?)
}
