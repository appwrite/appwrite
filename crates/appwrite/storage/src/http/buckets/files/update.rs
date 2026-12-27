//! `PUT /v1/storage/buckets/:bucketId/files/:fileId`:
//! `Modules/Storage/Http/Buckets/Files/Update.php`.

use serde_json::Value as Json;
use utopia_database::value::list;
use utopia_database::{Document, Permission, PermissionType, Value};
use utopia_http::Response;
use utopia_storage::validator::FileExt;
use utopia_validators::object::{Text, Type, Validator};

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::{AGGREGATED_PERMISSIONS, Bucket, validate_caller_roles};
use crate::http::buckets::{PermissionsParam, optional_permissions};
use crate::schema::{bucket as bucket_attr, file as file_attr};
use crate::{FILES_WRITE, WRITE_LIMITS, model};

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Bucket unique ID."),
    appwrite_core::param!("fileId", params::Uid, "File ID."),
    appwrite_core::param!("name", crate::contract::Field::Filename, "File name."),
    appwrite_core::param!("permissions", crate::contract::Field::BucketPermissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
} }

const SDK: params::Contract = crate::contract::files(
    "Update file",
    "Update a file by its unique ID. Only users with write permissions have access to update this resource.",
    Params::FIELDS,
    &[(200, "file")],
);

pub const ROUTE: Route = route!(
    PUT "/v1/storage/buckets/:bucketId/files/:fileId",
    name: "updateFile",
    scopes: FILES_WRITE,
    event: Some("buckets.[bucketId].files.[fileId].update"),
    audit: ("file.update", "file/{response.$id}"),
    abuse: WRITE_LIMITS,
    usage: "bucket/{request.bucketId}/file/{response.$id}",
    contract: SDK,
    action: action
);

/// `Appwrite\Utopia\Database\Validator\Filename`: `Text(length)` without ASCII control characters
/// (`< 32` or `127`).
struct Filename(usize);

impl Validator for Filename {
    fn description(&self) -> String {
        format!("{} and must not contain control characters", Text::new(self.0).description())
    }

    fn is_valid(&self, value: &Json) -> bool {
        let Some(text) = value.as_str() else { return false };
        Text::new(self.0).is_valid(value) && text.bytes().all(|b| b >= 32 && b != 127)
    }

    fn kind(&self) -> Type {
        Type::String
    }
}

/// `PUT /v1/storage/buckets/:bucketId/files/:fileId`: updates a file's name and/or permissions.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let file_id = context.required_str("fileId", &uid())?;
    let name = match context.optional("name", Json::Null, &Filename(128))? {
        Json::String(s) => Some(s),
        _ => None,
    };
    let permissions = optional_permissions(context, PermissionsParam::all())?;

    let db = context.db()?;
    let bucket = Bucket::find_for(context, &db, &bucket_id, PermissionType::Update).await?;

    // Read permission should not be required for update.
    let file = db.authorization().skip(db.get_document(&bucket.collection, &file_id, Vec::new(), false)).await?;
    if file.is_empty() {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }

    // Aggregate `write(...)` into `update(...)` + `delete(...)` and check caller roles.
    let permissions = match permissions {
        Some(raw) => {
            let aggregated = Permission::aggregate(&raw, &AGGREGATED_PERMISSIONS)?;
            validate_caller_roles(context, &aggregated)?;
            Some(aggregated)
        }
        None => None,
    };

    // Only what the caller sent, so the update keeps the other values the row it locks holds.
    let mut updates = Document::empty();
    if let Some(permissions) = permissions {
        updates.put("$permissions", list(permissions.iter().map(|p| Value::from(p.as_str()))));
    }
    if let Some(new_name) = name {
        let allowed_extensions = bucket.document.strings(bucket_attr::ALLOWED_FILE_EXTENSIONS);
        if !allowed_extensions.is_empty()
            && new_name != file.string_or_empty(file_attr::NAME)
            && !FileExt::new(&allowed_extensions).is_valid(&Json::String(new_name.clone()))
        {
            return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, "File extension not allowed"));
        }
        updates.put(file_attr::NAME, Value::from(new_name.as_str()));
    }

    context.commit();

    let updated = match bucket.read(&db, db.update_document(&bucket.collection, &file_id, updates)).await {
        Ok(document) => document,
        Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        Err(error) => return Err(error.into()),
    };

    context.events.params.push(("bucketId".to_owned(), bucket.document.id().to_owned()));
    context.events.params.push(("fileId".to_owned(), updated.id().to_owned()));
    context.events.bucket = Some(bucket.event_context());

    Ok(model::respond(model::file(&updated)))
}
