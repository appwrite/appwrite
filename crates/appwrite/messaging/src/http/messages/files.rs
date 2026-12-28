//! The files a message carries: an email's attachments and a push's image.

use php_std::encoding::{QueryEncoding, http_build_query};
use serde_json::{Map, Value as Json, json};
use utopia_database::value::{Array, list};
use utopia_database::{Database, Document, Value};

use appwrite_core::auth::jwt;
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

use super::write::time;

/// `APP_PUSH_IMAGE_TOKEN_DURATION`: how long after its delivery a push's image can be fetched.
const TOKEN_DURATION: i64 = 60 * 60 * 24 * 15;

/// Devices and the worker read these files without the caller's rights, so the caller needs them.
pub(super) fn authorize(context: &ActionContext<'_>, message: &'static str) -> Result<()> {
    if context.has_scope("files.read") {
        return Ok(());
    }
    Err(Error::with_message(ErrorType::GeneralUnauthorizedScope, message))
}

async fn find(db: &Database, bucket_id: &str, file_id: &str) -> Result<(Document, Document)> {
    let bucket = db.get_document("buckets", bucket_id, Vec::new(), false).await?;
    if bucket.is_empty() {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    let file = db.get_document(&format!("bucket_{}", sequence_text(&bucket)), file_id, Vec::new(), false).await?;
    if file.is_empty() {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }
    Ok((bucket, file))
}

/// `CompoundUID::parse()`, of which a file is the first two.
fn parse(compound: &str) -> (&str, &str) {
    let mut ids = compound.split(':');
    (ids.next().unwrap_or_default(), ids.next().unwrap_or_default())
}

pub(super) async fn attachments(db: &Database, compounds: Option<Vec<String>>) -> Result<Value> {
    let Some(compounds) = compounds else { return Ok(Value::Null) };
    let mut files = Vec::with_capacity(compounds.len());
    for compound in &compounds {
        let (bucket_id, file_id) = parse(compound);
        find(db, bucket_id, file_id).await?;
        files.push(Value::Array(reference(bucket_id, file_id)));
    }
    Ok(list(files))
}

fn reference(bucket_id: &str, file_id: &str) -> Array {
    let mut reference = Array::new();
    reference.set("bucketId".into(), Value::from(bucket_id));
    reference.set("fileId".into(), Value::from(file_id));
    reference
}

/// A push's image, with the URL devices fetch it at until its token expires.
pub(super) struct Image {
    bucket: Document,
    file: Document,
}

impl Image {
    /// An image the caller names.
    pub async fn named(db: &Database, compound: &str) -> Result<Self> {
        let (bucket_id, file_id) = parse(compound);
        let (bucket, file) = find(db, bucket_id, file_id).await?;
        if !["image/png", "image/jpeg"].contains(&file.string_or_empty("mimeType").as_str()) {
            return Err(Error::new(ErrorType::StorageFileTypeUnsupported));
        }
        Ok(Self { bucket, file })
    }

    /// The image a push already has.
    pub async fn stored(db: &Database, image: &Value) -> Result<Self> {
        let id = |key: &str| match image {
            Value::Array(fields) => fields.get_str(key).map(utopia_database::value::to_text).unwrap_or_default(),
            _ => String::new(),
        };
        let (bucket, file) = find(db, &id("bucketId"), &id("fileId")).await?;
        Ok(Self { bucket, file })
    }

    /// `scheduled_at` is when the push goes out, now for none.
    pub fn sign(&self, context: &ActionContext<'_>, scheduled_at: Option<&str>) -> Value {
        let delivery = scheduled_at.and_then(time).unwrap_or_else(now);
        let project = context.project();
        let (bucket_id, file_id) = (self.bucket.id(), self.file.id());
        let claims = [
            ("resourceType", Json::from("files")),
            ("projectId", Json::from(project.id.as_str())),
            ("bucketId", Json::from(bucket_id)),
            ("fileId", Json::from(file_id)),
            ("bucketInternalId", Json::from(sequence_text(&self.bucket))),
            ("fileInternalId", Json::from(sequence_text(&self.file))),
            ("exp", Json::from(delivery + TOKEN_DURATION)),
        ];
        let claims: Map<String, Json> = claims.into_iter().map(|(name, value)| (name.to_owned(), value)).collect();
        let token = jwt::encode(&context.config().signing_key, claims, TOKEN_DURATION);
        // `Project::getAddress()`: an environment is addressed through its project.
        let parent = project.document.string_or_empty("parentId");
        let query = if parent.is_empty() {
            json!({"project": project.id, "token": token})
        } else {
            json!({"project": parent, "environment": project.document.string_or_empty("environmentId"), "token": token})
        };
        let query = http_build_query(&query, b"", None, QueryEncoding::Rfc1738);
        let scheme = match utopia_system::env("_APP_OPTIONS_FORCE_HTTPS").as_deref() {
            Some("disabled") => "http",
            _ => "https",
        };
        let hostname = context.config().platform["apiHostname"].as_str().unwrap_or_default();
        let url = format!(
            "{scheme}://{hostname}/v1/storage/buckets/{bucket_id}/files/{file_id}/view?{}",
            String::from_utf8_lossy(&query)
        );
        let mut image = reference(bucket_id, file_id);
        image.set("url".into(), Value::from(url.as_str()));
        Value::Array(image)
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}
