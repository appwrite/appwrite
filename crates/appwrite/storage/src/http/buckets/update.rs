//! `PUT /v1/storage/buckets/:bucketId`: `Modules/Storage/Http/Buckets/Update.php`.

use serde_json::Value as Json;
use utopia_database::collection::Update as CollectionUpdate;
use utopia_database::value::list;
use utopia_database::{Document, Permission, Value};
use utopia_http::Response;
use utopia_validators::object::{ArrayList, Boolean, Nullable, Range, Text, WhiteList};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::{
    AGGREGATED_PERMISSIONS, COMPRESSIONS, LIMIT_ARRAY_PARAMS_SIZE, PermissionsParam, max_file_size_limit,
    optional_permissions,
};
use crate::schema::{self, bucket as bucket_attr};
use crate::{BUCKETS_WRITE, model};

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Bucket unique ID."),
    appwrite_core::param!("name", crate::contract::Field::Name { update: true }, "Bucket name"),
    appwrite_core::param!("permissions", crate::contract::Field::BucketPermissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    appwrite_core::param!("fileSecurity", crate::contract::Field::LooseBoolean, "Enables configuring permissions for individual file. A user needs one of file or bucket level permissions to access a file. By default, the current setting is kept. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    appwrite_core::param!("enabled", crate::contract::Field::LooseBoolean, "Is bucket enabled? When set to 'disabled', users cannot access the files in this bucket but Server SDKs with and API key can still access the bucket. No files are lost when this is toggled. By default, the current setting is kept."),
    appwrite_core::param!("maximumFileSize", crate::contract::Field::FileSize { update: true }, "Maximum file size allowed in bytes. Maximum allowed value is {storageLimit}. Set to 0 to use the server or plan limit. By default, the current limit is kept."),
    appwrite_core::param!("allowedFileExtensions", crate::contract::Field::Extensions { update: true }, "Allowed file extensions. Maximum of 100 extensions are allowed, each 64 characters long. By default, the current list is kept."),
    appwrite_core::param!("compression", crate::contract::Field::Compression { update: true }, "Compression algorithm chosen for compression. Can be one of none, [gzip](https://en.wikipedia.org/wiki/Gzip), or [zstd](https://en.wikipedia.org/wiki/Zstd), For file size above 20MB compression is skipped even if it's enabled. By default, the current setting is kept."),
    appwrite_core::param!("encryption", crate::contract::Field::LooseBoolean, "Is encryption enabled? Files of any size are encrypted. By default, the current setting is kept."),
    appwrite_core::param!("antivirus", crate::contract::Field::LooseBoolean, "Is virus scanning enabled? For file size above 20MB AntiVirus scanning is skipped even if it's enabled. By default, the current setting is kept."),
    appwrite_core::param!("transformations", crate::contract::Field::LooseBoolean, "Are image transformations enabled? By default, the current setting is kept."),
    appwrite_core::param!("description", crate::contract::Field::Description { update: true }, "Optional description for the bucket."),
    appwrite_core::param!("stripMetadata", crate::contract::Field::LooseBoolean, "Remove metadata such as location, device and capture time from uploaded images. The color profile and orientation are kept. For file size above 20MB metadata is not removed even if it's enabled. By default, the current setting is kept."),
} }

const SDK: params::Contract = crate::contract::buckets(
    "Update bucket",
    "Update a storage bucket by its unique ID.",
    Params::FIELDS,
    &[(200, "bucket")],
);

pub const ROUTE: Route = route!(
    PUT "/v1/storage/buckets/:bucketId",
    name: "updateBucket",
    scopes: BUCKETS_WRITE,
    event: Some("buckets.[bucketId].update"),
    audit: ("bucket.update", "bucket/{response.$id}"),
    usage: "bucket/{response.$id}",
    contract: SDK,
    action: action
);

/// `PUT /v1/storage/buckets/:bucketId`: updates a bucket's settings sparsely inside a transaction
/// and propagates permission / `fileSecurity` changes to its `bucket_<sequence>` collection.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let name = context.required_str("name", &Text::new(128))?;
    let permissions = optional_permissions(context, PermissionsParam::all())?;
    let file_security = optional_nullable_bool(context, "fileSecurity")?;
    let enabled = optional_nullable_bool(context, "enabled")?;
    let max_limit = max_file_size_limit(context);
    let maximum_file_size =
        match context.optional("maximumFileSize", Json::Null, &Nullable(Range::new(0, max_limit)))? {
            Json::Null => None,
            value => Range::value(&value),
        };
    let allowed_file_extensions = match context.optional(
        "allowedFileExtensions",
        Json::Null,
        &Nullable(ArrayList::new(Text::new(64), LIMIT_ARRAY_PARAMS_SIZE)),
    )? {
        Json::Array(items) => {
            Some(items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect::<Vec<String>>())
        }
        _ => None,
    };
    let compression = match context.optional("compression", Json::Null, &Nullable(WhiteList::strict(&COMPRESSIONS)))? {
        Json::String(s) => Some(s),
        _ => None,
    };
    let encryption = optional_nullable_bool(context, "encryption")?;
    let antivirus = optional_nullable_bool(context, "antivirus")?;
    let transformations = optional_nullable_bool(context, "transformations")?;
    let description = match context.optional("description", Json::Null, &Nullable(Text::with_min(1024, 0)))? {
        Json::String(s) => Some(s),
        _ => None,
    };
    let strip_metadata = optional_nullable_bool(context, "stripMetadata")?;

    let permissions = match permissions {
        Some(raw) => Some(Permission::aggregate(&raw, &AGGREGATED_PERMISSIONS)?),
        None => None,
    };

    let mut base_updates = Document::empty();
    if let Some(perms) = &permissions {
        base_updates.put("$permissions", list(perms.iter().map(|p| Value::from(p.as_str()))));
    }
    if let Some(v) = file_security {
        base_updates.put(bucket_attr::FILE_SECURITY, Value::Bool(v));
    }
    if let Some(v) = enabled {
        base_updates.put(bucket_attr::ENABLED, Value::Bool(v));
    }
    if let Some(v) = maximum_file_size {
        base_updates.put(bucket_attr::MAXIMUM_FILE_SIZE, Value::Int(v));
    }
    if let Some(exts) = &allowed_file_extensions {
        base_updates.put(bucket_attr::ALLOWED_FILE_EXTENSIONS, list(exts.iter().map(|e| Value::from(e.as_str()))));
    }
    if let Some(v) = &compression {
        base_updates.put(bucket_attr::COMPRESSION, Value::from(v.as_str()));
    }
    if let Some(v) = encryption {
        base_updates.put(bucket_attr::ENCRYPTION, Value::Bool(v));
    }
    if let Some(v) = antivirus {
        base_updates.put(bucket_attr::ANTIVIRUS, Value::Bool(v));
    }
    if let Some(v) = transformations {
        base_updates.put(bucket_attr::TRANSFORMATIONS, Value::Bool(v));
    }
    if let Some(v) = &description {
        base_updates.put(bucket_attr::DESCRIPTION, Value::from(v.as_str()));
    }
    if let Some(v) = strip_metadata {
        base_updates.put(bucket_attr::STRIP_METADATA, Value::Bool(v));
    }

    let db = context.db()?;
    context.commit();

    // Return Ok(None) on missing bucket instead of Err so `with_transaction` does not retry a 404.
    let updated = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let bucket_id = bucket_id.clone();
        let name = name.clone();
        let description = description.clone();
        let mut updates = base_updates.clone();
        async move {
            let bucket = db.get_document(schema::BUCKETS, &bucket_id, Vec::new(), true).await?;
            if bucket.is_empty() {
                return Ok(None);
            }
            let effective_desc = description.unwrap_or_else(|| bucket.string_or_empty(bucket_attr::DESCRIPTION));
            let search = format!("{} {} {}", bucket.id(), name, effective_desc);
            updates.put(bucket_attr::NAME, Value::from(name.as_str()));
            updates.put(bucket_attr::SEARCH, Value::from(search.as_str()));
            let updated = db.update_document(schema::BUCKETS, bucket.id(), updates).await?;
            Ok(Some(updated))
        }
    }))
    .await?;

    let Some(bucket) = updated else {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    };

    let collection_id = schema::bucket_collection(&sequence_text(&bucket));
    db.update_collection(&collection_id, CollectionUpdate { permissions, document_security: file_security }).await?;

    context.events.params.push(("bucketId".to_owned(), bucket.id().to_owned()));

    Ok(model::respond(model::bucket(&bucket)))
}

fn optional_nullable_bool(context: &Context, key: &str) -> Result<Option<bool>> {
    match context.optional(key, Json::Null, &Nullable(Boolean::LOOSE))? {
        Json::Null => Ok(None),
        Json::Bool(b) => Ok(Some(b)),
        Json::Number(n) => Ok(Some(n.as_i64().unwrap_or(0) != 0)),
        Json::String(s) => Ok(Some(matches!(s.as_str(), "true" | "1"))),
        _ => Ok(None),
    }
}
