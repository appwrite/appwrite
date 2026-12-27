//! Where ffmpeg reads a source from. It is copied only when it must be: a file on a local device is
//! read where it is, one on S3 through a presigned URL, and one encrypted in segments through the
//! Storage API, which decrypts just the segments each range covers.
//!
//! Either URL carries a credential, which is kept off spans, logs and stored errors.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use utopia_client::Client;
use utopia_database::{Database, Document};
use utopia_storage::{Device, Local, S3};

use crate::db::Project;
use crate::document::Attributes as _;
use crate::encryption::Encryption;
use crate::failure::{Error, Kind, Result};

/// Seconds kept on a credential beyond the encode timeout, for the probe and the captions before it.
const SLACK: u64 = 3600;

/// The longest an ephemeral API key is accepted for.
const KEY_SECONDS: u64 = 86400;

/// How long the API is given to answer for a source before it is copied instead.
const API_TIMEOUT: Duration = Duration::from_secs(10);

/// The requests of a job are not counted as the project's traffic.
const DISABLED_METRICS: [&str; 3] = ["network.requests", "network.inbound", "network.outbound"];

/// A source ffmpeg can open.
#[derive(Debug, Default, PartialEq)]
pub struct Source {
    /// A path, or a URL.
    pub path: String,
    /// What a URL is requested with.
    pub headers: Vec<(&'static str, String)>,
    /// How it is read: `appwrite`, `s3`, `local` or `copy`.
    pub read: &'static str,
    /// Why it is read that way.
    pub why: String,
    /// Set when the API was asked first and refused.
    pub refused: bool,
}

/// What it takes to reach the API for a source.
pub struct Api<'a> {
    /// Its host inside the network; empty when the worker has no way to reach it.
    pub host: &'a str,
    pub signing_key: &'a str,
}

/// The file `row` was created from.
///
/// Bucket and file IDs can be used again once deleted, so what is found under them must still have
/// the internal IDs recorded when access was checked. Rows older than a bucket's internal ID leave it
/// empty.
pub async fn file(db: &Database, row: &Document) -> Result<Document> {
    let bucket = db.get_document("buckets", &row.text("bucketId"), Vec::new(), false).await?;
    let recorded = row.text("bucketInternalId");
    if bucket.is_empty() || (!recorded.is_empty() && bucket.internal_id() != recorded) {
        return Err(Error::rejected(Kind::BucketNotFound));
    }
    let collection = format!("bucket_{}", bucket.internal_id());
    let file = db.get_document(&collection, &row.text("fileId"), Vec::new(), false).await?;
    if file.is_empty() || file.internal_id() != row.text("fileInternalId") {
        return Err(Error::rejected(Kind::FileNotFound));
    }
    Ok(file)
}

/// Finds where the encrypted or plain file of `encryption` is read from, copying it to `dir` when
/// there is no other way. `cap` is the most seconds an encode may take, 0 for no limit.
pub async fn locate(
    device: &dyn Device,
    encryption: &Encryption<'_>,
    project: &Project,
    api: &Api<'_>,
    cap: u64,
    dir: &Path,
) -> Result<Source> {
    let file = encryption.file;
    // A credential has to outlive the longest encode the timeout allows. One that expires while the
    // source is read fails a later range, so a source no credential can cover is copied.
    let expires = cap.saturating_add(SLACK);
    let copy = async |why: String, refused: bool| {
        let path = download(device, encryption, dir).await?;
        Ok(Source { path, headers: Vec::new(), read: "copy", why, refused })
    };

    if encryption.segmented() {
        let why = if api.host.is_empty() {
            "encrypted in segments, and no API host is set"
        } else if cap == 0 {
            "encrypted in segments, and no encode timeout bounds an API key"
        } else if expires > KEY_SECONDS {
            "encrypted in segments, and the encode timeout outlasts an API key"
        } else {
            let (bucket, id) = (file.text("bucketId"), file.id());
            let path = format!("http://{}/v1/storage/buckets/{bucket}/files/{id}/download", api.host);
            // A key is only taken with the project it was issued for named beside it.
            let key = key(api.signing_key, project, expires)?;
            let headers = vec![("X-Appwrite-Project", project.id.clone()), ("X-Appwrite-Key", key)];
            // The API can refuse a project the worker may still read for: one that is paused, over a
            // limit, or behind its own rules.
            let Some(refusal) = refusal(&path, &headers).await else {
                let why = "encrypted in segments, decrypted by the API range by range".to_owned();
                return Ok(Source { path, headers, read: "appwrite", why, refused: false });
            };
            eprintln!("Storage API did not serve file {id} of project {} ({refusal}), copying it instead", project.id);
            return copy(format!("encrypted in segments, and the API did not serve it: {refusal}"), true).await;
        };
        return copy(why.to_owned(), false).await;
    }

    let why = match (encryption.encrypted(), encryption.compression()) {
        (true, Some(compression)) => Some(format!("encrypted, and compressed with {compression}")),
        (true, None) => Some("encrypted whole, not in segments".to_owned()),
        (false, Some(compression)) => Some(format!("compressed with {compression}")),
        (false, None) => None,
    };
    if let Some(why) = why {
        return copy(why, false).await;
    }

    let path = file.text("path");
    if device.as_any().is::<Local>() {
        found(device, &path).await?;
        let why = "stored as is on a local device".to_owned();
        return Ok(Source { path, read: "local", why, ..Source::default() });
    }
    let Some(s3) = device.as_any().downcast_ref::<S3>() else {
        return copy("its device is neither local nor S3".to_owned(), false).await;
    };
    found(device, &path).await?;
    if cap == 0 {
        return copy("no encode timeout bounds a presigned URL".to_owned(), false).await;
    }
    match i64::try_from(expires).ok().filter(|expires| *expires <= S3::MAX_PRESIGN_SECONDS) {
        None => copy("the encode timeout outlasts a presigned URL".to_owned(), false).await,
        Some(expires) => {
            let path = s3.presigned_url(&path, expires, None)?;
            Ok(Source { path, read: "s3", why: "stored as is on S3".to_owned(), ..Source::default() })
        }
    }
}

/// Copies the file to `dir`, decrypted and decompressed, and returns its path there.
pub async fn download(device: &dyn Device, encryption: &Encryption<'_>, dir: &Path) -> Result<String> {
    let path = encryption.file.text("path");
    found(device, &path).await?;
    let name = Path::new(&path).file_name().unwrap_or_default();
    let target = dir.join(name).to_string_lossy().into_owned();
    encryption.copy(device, &Local::new("/"), &target).await?;
    Ok(target)
}

async fn found(device: &dyn Device, path: &str) -> Result<()> {
    if device.exists(path).await? { Ok(()) } else { Err(Error::rejected(Kind::FileNotFound)) }
}

/// An API key for this job alone, which reads files for `seconds`.
fn key(signing_key: &str, project: &Project, seconds: u64) -> Result<String> {
    let expires = php_std::datetime::time().saturating_add_unsigned(seconds);
    let claims = json!({
        "purpose": "key",
        "projectId": project.id,
        "projectSequence": project.sequence,
        "disabledMetrics": DISABLED_METRICS,
        "scopes": ["files.read"],
        "exp": expires,
    });
    let token = utopia_auth::jwt::Hs256::new(signing_key.as_bytes()).and_then(|signer| signer.sign(&claims));
    Ok(format!("ephemeral_{}", token.map_err(|error| Error::other(format!("Failed to sign an API key: {error}")))?))
}

/// Why the API does not serve a range of the source, asked for its first byte: its status and error
/// type, or that it could not be reached. `None` when it does.
async fn refusal(url: &str, headers: &[(&'static str, String)]) -> Option<String> {
    let client = Client::new().with_connect_timeout(API_TIMEOUT).with_timeout(API_TIMEOUT);
    let mut request = client.get(url).header("Range", "bytes=0-0");
    for (name, value) in headers {
        request = request.header(*name, value.as_str());
    }
    // The failure itself is left out: a transport message can quote the request.
    let Ok(response) = request.send().await else {
        return Some("request failed".to_owned());
    };
    if response.status() == 206 {
        return None;
    }
    let body: Value = serde_json::from_slice(response.body()).unwrap_or_default();
    let kind = body["type"].as_str().map(|kind| format!(" {kind}")).unwrap_or_default();
    Some(format!("status {}{kind}", response.status().as_u16()))
}
