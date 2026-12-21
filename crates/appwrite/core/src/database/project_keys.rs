//! Reading values encrypted with a project key: the key rows of `projectKeys`
//! (`Appwrite\Encryption\Project\Keys`) and the project that owns a stored value
//! (`Appwrite\Database\Factory::getProject()`).

use std::sync::{Arc, RwLock};

use serde_json::{Map, Value};
use utopia_database::value::to_text;
use utopia_database::{Database, Document};
use zeroize::Zeroizing;

use crate::crypto;

/// Opens the platform database (`dbForPlatform`), which holds the `projectKeys` rows.
pub type OpenPlatform = Arc<dyn Fn() -> crate::Result<Database> + Send + Sync>;

/// The platform database's namespace, and how to open it.
struct Platform {
    namespace: String,
    open: OpenPlatform,
}

/// The process's platform database, as the filters are the process's.
static PLATFORM: RwLock<Option<Arc<Platform>>> = RwLock::new(None);

/// Reads project keys from the database `open` gives, the platform database under `namespace`.
pub fn read_from(namespace: &str, open: OpenPlatform) {
    let platform = Arc::new(Platform { namespace: namespace.to_owned(), open });
    *PLATFORM.write().unwrap_or_else(|e| e.into_inner()) = Some(platform);
}

/// The wrapper `Wrapper\Env` names on the rows it seals.
const ENV_WRAPPER: &str = "env";

/// `Project\Keys::ALGORITHM`: the only algorithm a key row may be for.
const ALGORITHM: &str = "aes-256-gcm";

/// `Project\Cipher::FIELDS`: the only fields a value naming a project key carries. A `key`
/// means AES-256-GCM with that key, so there is no `method` or `version`.
const FIELDS: [&str; 4] = ["data", "iv", "tag", "key"];

/// `Project\Cipher::decrypt()` of the stored `fields` of `attribute` of `document`, read through
/// `database`: the exact bytes of a value encrypted with the project key it names. Fails when the
/// owning project cannot be told, the value carries other fields, the key is another project's,
/// its row is missing or does not unwrap, or the value was encrypted for another project,
/// collection, attribute or row.
pub async fn decrypt(
    fields: &Map<String, Value>,
    database: &Database,
    document: &Document,
    attribute: &str,
) -> Result<Vec<u8>, String> {
    let platform = PLATFORM
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| "Project keys are not readable: no platform database.".to_owned())?;

    // What `Owner::getProject()` and `Cipher::assertStoredAt()` refuse.
    let collection = document.collection();
    if platform.namespace.is_empty() || collection.is_empty() || attribute.is_empty() {
        return Err(
            "An encrypted value needs a platform namespace, a collection and an attribute to find its project."
                .to_owned(),
        );
    }
    let opened = (platform.open)().map_err(|e| format!("Project keys are not readable: {e}"))?;
    // A platform row reads its key on the caller's handle, which may hold the pool's only connection.
    let on_platform = super::is_platform(database, &opened).await;
    let project = super::get_project(database, on_platform, collection, document);
    if project.is_empty() {
        return Err(format!("No owning project for encrypted attribute '{attribute}' of collection '{collection}'."));
    }
    // A value is bound to its row: a read that did not carry the row's `$id` fails closed.
    let id = document.id();
    if id.is_empty() {
        return Err("An encrypted value needs its project, collection, attribute and row $id.".to_owned());
    }

    let name = format!("{collection}.{attribute}");
    let Some((key_project, key_version)) =
        fields.get("key").and_then(Value::as_str).and_then(|key| key.rsplit_once(':'))
    else {
        return Err(format!("Encrypted value of {name} does not name a project key."));
    };
    let key_id = format!("{key_project}:{key_version}");
    let version = key_version
        .parse::<u64>()
        .ok()
        .filter(|_| key_version.bytes().all(|b| b.is_ascii_digit()) && !key_version.starts_with('0'))
        .ok_or_else(|| format!("Encrypted value of {name} does not name a project key version."))?;
    if key_project != project {
        return Err(format!(
            "Encrypted value of {name} names project key {key_id}, but is stored in project {project}."
        ));
    }
    let unexpected: Vec<&str> = fields.keys().map(String::as_str).filter(|field| !FIELDS.contains(field)).collect();
    if !unexpected.is_empty() {
        return Err(format!("Encrypted value of {name} has unexpected fields: {}.", unexpected.join(", ")));
    }
    let data = fields.get("data").and_then(Value::as_str);
    let iv = fields.get("iv").and_then(bytes::<12>);
    let tag = fields.get("tag").and_then(bytes::<16>);
    let (Some(data), Some(iv), Some(tag)) = (data, iv, tag) else {
        return Err(format!("Encrypted value of {name} is malformed."));
    };

    let key = key(if on_platform { database } else { &opened }, &project, version).await?;
    let aad = aad(&project, collection, attribute, id);
    crypto::open_with_project_key(&key, data, &iv, &tag, aad.as_bytes())
        .ok_or_else(|| format!("Encrypted value of {name} does not decrypt with project key {key_id}."))
}

/// `Storage\Encryption::FIELDS`: the only fields of a file envelope wrapped by a project key.
const FILE_FIELDS: [&str; 2] = ["key", "projectKey"];

/// `Storage\Encryption::unwrap()`: the key of file `file_id`, sealed in its `envelope`
/// (`{key, projectKey}`) with the project key `projectKey` names, read from `platform`. `key` is
/// base64 of the IV, the sealed 32-byte key and the tag, authenticated with the project, bucket
/// and file the file is read at, so it opens nowhere else. Fails with PHP's messages.
pub async fn file_key(
    platform: &Database,
    envelope: &Map<String, Value>,
    project_internal_id: &str,
    bucket_internal_id: &str,
    file_id: &str,
) -> Result<Zeroizing<Vec<u8>>, String> {
    let unexpected: Vec<&str> =
        envelope.keys().map(String::as_str).filter(|field| !FILE_FIELDS.contains(field)).collect();
    if !unexpected.is_empty() {
        return Err(format!(
            "Unable to unwrap the key of file {file_id}: its envelope has unexpected fields: {}.",
            unexpected.join(", ")
        ));
    }

    // `explode(':', $projectKey, 2)`, then `ctype_digit()` of the version.
    let named = envelope.get("projectKey").map(to_php_string).unwrap_or_default();
    let (sequence, version) = named.split_once(':').unwrap_or((&named, ""));
    let version = Some(version)
        .filter(|version| !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|version| version.parse::<u64>().ok());
    let Some(version) = version.filter(|_| sequence == project_internal_id) else {
        return Err(format!("Unable to unwrap the key of file {file_id}: it is not wrapped by a key of this project."));
    };

    let project_key = key(platform, project_internal_id, version)
        .await
        .map_err(|e| format!("Unable to load the project key: {e}"))?;

    let failed = || format!("Unable to unwrap the key of file {file_id} with project key {named}.");
    let wrapped = envelope.get("key").map(to_php_string).unwrap_or_default();
    let bytes = php_std::encoding::base64_decode(wrapped.as_bytes(), true)
        .filter(|bytes| bytes.len() == FILE_IV_LENGTH + FILE_KEY_LENGTH + FILE_TAG_LENGTH)
        .ok_or_else(failed)?;
    let (iv, rest) = bytes.split_at(FILE_IV_LENGTH);
    let (sealed, tag) = rest.split_at(FILE_KEY_LENGTH);
    let aad = format!("appwrite/file-key/1|{project_internal_id}|{bucket_internal_id}|{file_id}");
    crypto::open_bytes_with_project_key(
        &project_key,
        sealed.to_vec(),
        iv.try_into().expect("12 bytes"),
        tag.try_into().expect("16 bytes"),
        aad.as_bytes(),
    )
    .map(Zeroizing::new)
    .ok_or_else(failed)
}

/// `Storage\Encryption`'s lengths of a wrapped file key.
const FILE_IV_LENGTH: usize = 12;
const FILE_KEY_LENGTH: usize = 32;
const FILE_TAG_LENGTH: usize = 16;

/// An envelope field as PHP's string functions see it: a string as is, a number as its digits.
fn to_php_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// `Project\Cipher::aad()`: what a value is bound to, its project, collection, attribute and
/// row `$id`.
pub fn aad(project: &str, collection: &str, attribute: &str, id: &str) -> String {
    format!("appwrite/1|{project}|{collection}|{attribute}|{id}")
}

/// `Project\Cipher::bytes()`: hex of exactly `N` bytes, so a short GCM tag is never accepted.
fn bytes<const N: usize>(hex: &Value) -> Option<[u8; N]> {
    let hex = hex.as_str().filter(|hex| hex.len() == N * 2)?;
    hex::decode(hex).ok()?.try_into().ok()
}

/// `Project\Keys::get()` and `Project\Cipher::key()`: the unwrapped key of `version` of the
/// project `project_internal_id`.
async fn key(platform: &Database, project_internal_id: &str, version: u64) -> Result<Zeroizing<[u8; 32]>, String> {
    let id = format!("{project_internal_id}-{version}");
    let row = platform
        .authorization()
        .skip(platform.get_document("projectKeys", &id, vec![], false))
        .await
        .map_err(|e| format!("Project key {id} is not readable: {e}"))?;
    if row.is_empty() {
        return Err(format!("Project key {id} not found."));
    }
    let text = |key: &str| row.get(key).map(to_text).unwrap_or_default();
    let wrapper = text("wrapper");
    if wrapper != ENV_WRAPPER {
        return Err(format!("Project key {id} is wrapped by {wrapper}, not {ENV_WRAPPER}."));
    }
    let algorithm = text("algorithm");
    if algorithm != ALGORITHM {
        return Err(format!("Project key {id} is for {algorithm}, which this server does not support."));
    }
    let context = format!("appwrite/project-key/1|{project_internal_id}|{version}");
    let key = crypto::unwrap_project_key(&text("wrappedKey"), &text("wrapperVersion"), &context)?;
    <[u8; 32]>::try_from(key.as_slice()).map(Zeroizing::new).map_err(|_| format!("Project key {id} is not 32 bytes."))
}
