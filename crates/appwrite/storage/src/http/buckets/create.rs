//! `POST /v1/storage/buckets`: `Modules/Storage/Http/Buckets/Create.php`.

use http::StatusCode;
use serde_json::Value as Json;
use utopia_database::value::list;
use utopia_database::{Attribute, Collection, Document, Index, Permission, Value};
use utopia_http::Response;
use utopia_query::OrderDirection::Asc;
use utopia_validators::object::{ArrayList, Range, Text, WhiteList};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::CustomId;
use appwrite_core::{Error, ErrorType, Result};

use super::{
    AGGREGATED_PERMISSIONS, COMPRESSIONS, LIMIT_ARRAY_PARAMS_SIZE, PermissionsParam, max_file_size_limit,
    optional_permissions,
};
use crate::schema::{self, bucket as bucket_attr};
use crate::{BUCKETS_WRITE, model};

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::CustomId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    appwrite_core::param!("name", crate::contract::Field::Name { update: false }, "Bucket name"),
    appwrite_core::param!("permissions", crate::contract::Field::BucketPermissions, "An array of permission strings. By default, no user is granted with any permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    appwrite_core::param!("fileSecurity", params::Bool(false), "Enables configuring permissions for individual file. A user needs one of file or bucket level permissions to access a file. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    appwrite_core::param!("enabled", params::Bool(true), "Is bucket enabled? When set to 'disabled', users cannot access the files in this bucket but Server SDKs with and API key can still access the bucket. No files are lost when this is toggled."),
    appwrite_core::param!("maximumFileSize", crate::contract::Field::FileSize { update: false }, "Maximum file size allowed in bytes. Maximum allowed value is {storageLimit}. Set to 0 to use the server or plan limit."),
    appwrite_core::param!("allowedFileExtensions", crate::contract::Field::Extensions { update: false }, "Allowed file extensions. Maximum of 100 extensions are allowed, each 64 characters long."),
    appwrite_core::param!("compression", crate::contract::Field::Compression { update: false }, "Compression algorithm chosen for compression. Can be one of none,  [gzip](https://en.wikipedia.org/wiki/Gzip), or [zstd](https://en.wikipedia.org/wiki/Zstd), For file size above 20MB compression is skipped even if it's enabled"),
    appwrite_core::param!("encryption", params::Bool(true), "Is encryption enabled? Files of any size are encrypted."),
    appwrite_core::param!("antivirus", params::Bool(true), "Is virus scanning enabled? For file size above 20MB AntiVirus scanning is skipped even if it's enabled"),
    appwrite_core::param!("transformations", params::Bool(true), "Are image transformations enabled?"),
    appwrite_core::param!("description", crate::contract::Field::Description { update: false }, "Optional description for the bucket."),
    appwrite_core::param!("stripMetadata", params::Bool(false), "Remove metadata such as location, device and capture time from uploaded images. The color profile and orientation are kept. For file size above 20MB metadata is not removed even if it's enabled."),
} }

const SDK: params::Contract = params::Contract {
    ..crate::contract::buckets("Create bucket", "Create a new storage bucket.", Params::FIELDS, &[(201, "bucket")])
};

pub const ROUTE: Route = route!(
    POST "/v1/storage/buckets",
    name: "createBucket",
    scopes: BUCKETS_WRITE,
    event: Some("buckets.[bucketId].create"),
    audit: ("bucket.create", "bucket/{response.$id}"),
    usage: "bucket/{response.$id}",
    contract: SDK,
    action: action
);

/// `POST /v1/storage/buckets`: creates a bucket document and its backing `bucket_<sequence>`
/// files collection.
pub async fn action(context: &mut Context) -> Result<Response> {
    let raw_bucket_id = context.required_str("bucketId", &CustomId)?;
    let name = context.required_str("name", &Text::new(128))?;
    let permissions = optional_permissions(context, PermissionsParam::all())?;
    let file_security = context.optional_bool("fileSecurity", false)?;
    let enabled = context.optional_bool("enabled", true)?;
    let max_limit = max_file_size_limit(context);
    let max_file_size_val = context.optional("maximumFileSize", Json::from(max_limit), &Range::new(0, max_limit))?;
    let maximum_file_size = Range::value(&max_file_size_val).unwrap_or(max_limit);
    let allowed_file_extensions = match context.optional(
        "allowedFileExtensions",
        Json::Array(Vec::new()),
        &ArrayList::new(Text::new(64), LIMIT_ARRAY_PARAMS_SIZE),
    )? {
        Json::Array(items) => items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect::<Vec<String>>(),
        _ => Vec::new(),
    };
    let compression = context
        .optional_str("compression", "none", &WhiteList::strict(&COMPRESSIONS))?
        .unwrap_or_else(|| "none".to_owned());
    let encryption = context.optional_bool("encryption", true)?;
    let antivirus = context.optional_bool("antivirus", true)?;
    let transformations = context.optional_bool("transformations", true)?;
    let description = context.optional_str("description", "", &Text::with_min(1024, 0))?.unwrap_or_default();
    let strip_metadata = context.optional_bool("stripMetadata", false)?;

    let bucket_id = if raw_bucket_id == "unique()" { appwrite_core::database::unique_id() } else { raw_bucket_id };
    let permissions = match permissions {
        Some(raw) => Permission::aggregate(&raw, &AGGREGATED_PERMISSIONS)?,
        None => Vec::new(),
    };

    let db = context.db()?;
    let mut doc = Document::empty();
    doc.put("$id", Value::from(bucket_id.as_str()));
    doc.put("$collection", Value::from(schema::BUCKETS));
    doc.put("$permissions", list(permissions.iter().map(|p| Value::from(p.as_str()))));
    doc.put(bucket_attr::NAME, Value::from(name.as_str()));
    doc.put(bucket_attr::DESCRIPTION, Value::from(description.as_str()));
    doc.put(bucket_attr::MAXIMUM_FILE_SIZE, Value::Int(maximum_file_size));
    doc.put(
        bucket_attr::ALLOWED_FILE_EXTENSIONS,
        list(allowed_file_extensions.iter().map(|e| Value::from(e.as_str()))),
    );
    doc.put(bucket_attr::FILE_SECURITY, Value::Bool(file_security));
    doc.put(bucket_attr::ENABLED, Value::Bool(enabled));
    doc.put(bucket_attr::COMPRESSION, Value::from(compression.as_str()));
    doc.put(bucket_attr::ENCRYPTION, Value::Bool(encryption));
    doc.put(bucket_attr::ANTIVIRUS, Value::Bool(antivirus));
    doc.put(bucket_attr::TRANSFORMATIONS, Value::Bool(transformations));
    doc.put(bucket_attr::STRIP_METADATA, Value::Bool(strip_metadata));
    let search = format!("{bucket_id} {name} {description}");
    doc.put(bucket_attr::SEARCH, Value::from(search.as_str()));

    context.commit();

    if let Err(error) = db.create_document(schema::BUCKETS, doc).await {
        if error.is_a(utopia_database::error::Kind::Duplicate) {
            return Err(Error::new(ErrorType::StorageBucketAlreadyExists));
        }
        return Err(error.into());
    }

    let bucket = db.get_document(schema::BUCKETS, &bucket_id, Vec::new(), false).await?;
    let collection_id = schema::bucket_collection(&sequence_text(&bucket));
    let collection = files_collection(&collection_id, permissions, file_security)?;

    // The files collection is DDL and cannot share a transaction with the document insert above,
    // and its name needs the document's sequence, so the document is committed first. A bucket
    // without its collection can never hold a file: remove it rather than leave an orphan.
    if let Err(error) = db.create_collection(collection).await {
        let _ = db.delete_document(schema::BUCKETS, &bucket_id).await;
        if error.is_a(utopia_database::error::Kind::Duplicate) {
            return Err(Error::new(ErrorType::StorageBucketAlreadyExists));
        }
        return Err(error.into());
    }

    context.events.params.push(("bucketId".to_owned(), bucket.id().to_owned()));

    let mut response = model::respond(model::bucket(&bucket));
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

/// The `files` collection schema (`app/config/collections/common.json` → `files`), instantiated as
/// `bucket_<sequence>`.
pub(crate) fn files_collection(id: &str, permissions: Vec<String>, document_security: bool) -> Result<Collection> {
    let attributes = vec![
        Attribute::string("bucketId", 255),
        Attribute::string("bucketInternalId", 255).required(true),
        Attribute::string("name", 2048),
        Attribute::string("path", 2048),
        Attribute::string("folder", 2048).default(""),
        Attribute::string("signature", 2048),
        Attribute::string("mimeType", 255),
        Attribute::string("metadata", 75000).filters(["json"]),
        Attribute::integer("sizeOriginal").size(Some(8)).signed(false),
        Attribute::integer("sizeActual").size(Some(8)).signed(false),
        Attribute::string("algorithm", 255),
        Attribute::string("comment", 2048),
        Attribute::string("openSSLVersion", 64),
        Attribute::string("openSSLCipher", 64),
        Attribute::string("openSSLTag", 2048),
        Attribute::string("openSSLIV", 2048),
        Attribute::integer("chunksTotal").signed(false),
        Attribute::integer("chunksUploaded").signed(false),
        Attribute::datetime("transformedAt").signed(false).filters(["datetime"]),
        Attribute::string("search", 16384),
    ];
    let indexes = vec![
        Index::fulltext("_key_search", ["search"]),
        Index::key("_key_bucket", ["bucketId"], vec![Some(255)], vec![Some(Asc)])?,
        Index::key("_key_name", ["name"], vec![Some(256)], vec![Some(Asc)])?,
        Index::key("_key_folder", ["folder"], vec![Some(256)], vec![Some(Asc)])?,
        Index::key("_key_signature", ["signature"], vec![Some(256)], vec![Some(Asc)])?,
        Index::key("_key_mimeType", ["mimeType"], Vec::new(), vec![Some(Asc)])?,
        Index::key("_key_sizeOriginal", ["sizeOriginal"], Vec::new(), vec![Some(Asc)])?,
        Index::key("_key_chunksTotal", ["chunksTotal"], Vec::new(), vec![Some(Asc)])?,
        Index::key("_key_chunksUploaded", ["chunksUploaded"], Vec::new(), vec![Some(Asc)])?,
        Index::key("_key_transformedAt", ["transformedAt"], Vec::new(), Vec::new())?,
    ];
    Ok(Collection::create(id, id, attributes, indexes, Some(permissions), document_security, Default::default())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keeps `files_collection()` in lockstep with `app/config/collections/common.json`'s `files`
    /// entry.
    #[test]
    fn files_collection_matches_common_json() {
        let common: Json =
            serde_json::from_str(include_str!("../../../../../../app/config/collections/common.json")).unwrap();
        let files = &common["files"];
        let collection = files_collection("bucket_1", Vec::new(), false).unwrap();

        let attrs = collection.attributes().unwrap();
        let expected_attrs = files["attributes"].as_array().unwrap();
        assert_eq!(attrs.len(), expected_attrs.len());
        for (actual, expected) in attrs.iter().zip(expected_attrs.iter()) {
            assert_eq!(actual.key, expected["key"].as_str().unwrap());
            assert_eq!(actual.kind.as_str(), expected["type"].as_str().unwrap(), "{}", actual.key);
            assert_eq!(actual.required, expected["required"].as_bool().unwrap_or(false), "{}", actual.key);
            assert_eq!(actual.signed, expected["signed"].as_bool().unwrap_or(true), "{}", actual.key);
            assert_eq!(actual.array, expected["array"].as_bool().unwrap_or(false), "{}", actual.key);
            if let Some(size) = expected["size"].as_i64() {
                assert_eq!(actual.size, Some(size), "{}", actual.key);
            }
            let expected_default = expected.get("default").cloned().unwrap_or(Json::Null);
            assert_eq!(actual.default.to_json(), expected_default, "default mismatch for {}", actual.key);
            let expected_filters: Vec<&str> = expected["filters"]
                .as_array()
                .map(|list| list.iter().map(|v| v.as_str().unwrap()).collect())
                .unwrap_or_default();
            let actual_filters: Vec<&str> = actual.filters.iter().map(String::as_str).collect();
            assert_eq!(actual_filters, expected_filters, "filters mismatch for {}", actual.key);
        }

        let indexes = collection.indexes().unwrap();
        let expected_indexes = files["indexes"].as_array().unwrap();
        assert_eq!(indexes.len(), expected_indexes.len());
        for (actual, expected) in indexes.iter().zip(expected_indexes.iter()) {
            assert_eq!(actual.key, expected["key"].as_str().unwrap());
            assert_eq!(actual.kind.as_str(), expected["type"].as_str().unwrap(), "{}", actual.key);
            let exp_attrs: Vec<&str> =
                expected["attributes"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
            let act_attrs: Vec<&str> = actual.attributes.iter().map(String::as_str).collect();
            assert_eq!(act_attrs, exp_attrs, "{}", actual.key);
            let exp_lengths: Vec<Option<i64>> = expected["lengths"]
                .as_array()
                .map(|list| list.iter().map(|v| v.as_i64()).collect())
                .unwrap_or_default();
            assert_eq!(actual.lengths, exp_lengths, "lengths mismatch for {}", actual.key);
            let exp_orders: Vec<Option<&str>> =
                expected["orders"].as_array().map(|list| list.iter().map(|v| v.as_str()).collect()).unwrap_or_default();
            let act_orders: Vec<Option<&str>> = actual.orders.iter().map(|o| o.map(|d| d.as_str())).collect();
            assert_eq!(act_orders, exp_orders, "orders mismatch for {}", actual.key);
        }
    }
}
