//! Reading values encrypted with a project key: the key rows of `projectKeys`
//! (`Appwrite\Encryption\Project\Keys`) and the project that owns a stored value
//! (`Appwrite\Database\Factory::getProject()`).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Map, Value};
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Kind, Query, WeakDatabase};
use zeroize::Zeroizing;

use super::Project;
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

/// `$platforms` of `filters.php`: one platform handle per caller handle, never one per value. `None`
/// when the caller is the platform's: its rows read their key and owner on the caller's own handle,
/// which may hold the pool's only connection.
static PLATFORMS: LazyLock<Mutex<HashMap<WeakDatabase, Option<Database>>>> = LazyLock::new(Mutex::default);

/// Reads project keys from the database `open` gives, the platform database under `namespace`.
pub fn read_from(namespace: &str, open: OpenPlatform) {
    let platform = Arc::new(Platform { namespace: namespace.to_owned(), open });
    *PLATFORM.write().unwrap_or_else(|e| e.into_inner()) = Some(platform);
    // Their handles are the previous platform's.
    PLATFORMS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    UNWRAPPED.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// `Project\Keys::TTL`: how long an unwrapped key is used for before its row is read again.
const TTL: Duration = Duration::from_secs(300);

/// An unwrapped key, and when its row is read again.
struct Unwrapped {
    key: Zeroizing<[u8; 32]>,
    expires: Instant,
}

/// `Project\Keys::$unwrapped`: the keys each caller handle has unwrapped, by the id of their row.
/// In memory only, for one request or queue message: a closed handle's keys are never used again
/// and are dropped by the next lookup, as an expired one is.
static UNWRAPPED: LazyLock<Mutex<HashMap<WeakDatabase, HashMap<String, Unwrapped>>>> = LazyLock::new(Mutex::default);

/// The key of row `id` that `caller` unwrapped less than [`TTL`] ago.
fn unwrapped(caller: &WeakDatabase, id: &str) -> Option<Zeroizing<[u8; 32]>> {
    let now = Instant::now();
    let mut handles = UNWRAPPED.lock().unwrap_or_else(|e| e.into_inner());
    handles.retain(|caller, keys| {
        keys.retain(|_, kept| kept.expires > now);
        !keys.is_empty() && caller.upgrade().is_some()
    });
    handles.get(caller)?.get(id).map(|kept| kept.key.clone())
}

/// The wrapper `Wrapper\Env` names on the rows it seals.
const ENV_WRAPPER: &str = "env";

/// `Project\Keys::ALGORITHM`: the only algorithm a key row may be for.
const ALGORITHM: &str = "aes-256-gcm";

/// `Project\Cipher::FIELDS`: the only fields a value naming a project key carries. A `key`
/// means AES-256-GCM with that key, so there is no `method` or `version`.
const FIELDS: [&str; 4] = ["data", "iv", "tag", "key"];

/// A `projectKeys` row's wrapped key and what it is wrapped with and for. Neither the row nor the
/// project's current version is kept in process memory, only the unwrapped key ([`UNWRAPPED`]): a
/// kept version would outlive a rotation's switch.
struct Row {
    wrapped_key: String,
    wrapper: String,
    wrapper_version: String,
    algorithm: String,
}

impl Row {
    fn of(stored: &Document) -> Self {
        let text = |key: &str| stored.get(key).map(to_text).unwrap_or_default();
        Self {
            wrapped_key: text("wrappedKey"),
            wrapper: text("wrapper"),
            wrapper_version: text("wrapperVersion"),
            algorithm: text("algorithm"),
        }
    }
}

/// The process's platform database, or why there is none.
fn platform() -> Result<Arc<Platform>, String> {
    PLATFORM
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| "Project keys are not readable: no platform database.".to_owned())
}

/// The metadata naming the project a project database is for, by `$sequence`.
pub const SEQUENCE: &str = "projectSequence";
/// The metadata holding that project's `encryptionKeyVersion`, as the request read it.
pub const VERSION: &str = "encryptionKeyVersion";

/// The key version `database` records for `project`, when it is that project's database and the
/// project has a key: `Keys::current()`'s answer, without reading the `projects` row again. A
/// version 0 is not used: the project may have been given its key since, so `current` reads the row.
fn recorded(database: &Database, project: &str) -> Option<u64> {
    let metadata = database.metadata();
    let get = |key: &str| metadata.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    if get(SEQUENCE).map(to_text).as_deref() != Some(project) {
        return None;
    }
    match get(VERSION) {
        Some(utopia_database::Value::Int(version)) if *version >= 1 => u64::try_from(*version).ok(),
        _ => None,
    }
}

/// The handle the keys of `database`'s rows are read on, and whether those are platform rows: the
/// caller's own then, else its one in [`PLATFORMS`], which checks out its own connection.
async fn handle(platform: &Platform, database: &Database) -> Result<(Database, bool), String> {
    let of = |kept: Option<Database>| kept.map_or_else(|| (database.clone(), true), |platform| (platform, false));
    let caller = database.downgrade();
    let kept = PLATFORMS.lock().unwrap_or_else(|e| e.into_inner()).get(&caller).cloned();
    if let Some(kept) = kept {
        return Ok(of(kept));
    }
    let opened = (platform.open)().map_err(|e| format!("Project keys are not readable: {e}"))?;
    let kept = if super::is_platform(database, &opened).await { None } else { Some(opened) };
    let mut platforms = PLATFORMS.lock().unwrap_or_else(|e| e.into_inner());
    platforms.retain(|caller, _| caller.upgrade().is_some());
    platforms.insert(caller, kept.clone());
    Ok(of(kept))
}

/// Whether `value` is empty, which the `encrypt` filter stores as it is in the row of a project without a key (see `filters.php`).
pub fn is_empty_value(value: impl AsRef<[u8]>) -> bool {
    matches!(value.as_ref(), b"" | b"[]" | b"{}")
}

/// The `encryptionKeyVersion` a `projects` row carries, 0 when it has none.
pub(super) fn version(project: &Document) -> u64 {
    project.get("encryptionKeyVersion").map(to_text).and_then(|version| version.parse().ok()).unwrap_or(0)
}

/// The stored JSON of a value encrypted with a project key: `Project\Cipher::encrypt()`'s
/// fields, in its order.
#[derive(Serialize)]
struct Stored {
    data: String,
    iv: String,
    tag: String,
    key: String,
}

/// `Project\Cipher::encrypt()` of `plain` with `iv` and version `version` of `project`'s `key`:
/// the exact JSON PHP stores.
fn seal(key: &[u8; 32], iv: &[u8; 12], plain: &[u8], project: &str, version: u64) -> String {
    let (data, iv, tag) = crypto::seal_with_project_key_iv(key, iv, plain);
    let stored = Stored { data, iv: hex::encode(iv), tag: hex::encode(tag), key: format!("{project}:{version}") };
    // Only ASCII strings: serde's JSON is `json_encode()`'s with `JSON_UNESCAPED_SLASHES`.
    serde_json::to_string(&stored).expect("strings serialize")
}

/// The `encrypt` filter's encode: `Project\Cipher::encrypt()` of `plain`, a value
/// of `document` of `collection`, written through `database`, with the current key of the
/// project that owns it. Fails, writing nothing, when the project cannot be told or has no
/// usable key; never falls back to the server key.
pub async fn encrypt(
    plain: &[u8],
    database: &Database,
    collection: &str,
    document: &Document,
) -> Result<String, String> {
    let platform = platform()?;
    if platform.namespace.is_empty() {
        return Err("An encrypted value needs a platform namespace to find its project.".to_owned());
    }
    let (platform, on_platform) = handle(&platform, database).await?;
    // The library's collection, not the document's: a bulk update's one document names none and
    // stands for every row. On the platform that tells the owner of a table that is all the
    // console's; one whose rows name their project is refused.
    let project = super::get_project(database, on_platform, collection, document).await?;
    if project.is_empty() {
        return Err(format!("No owning project for encrypted values of collection '{collection}'."));
    }
    // The project's own row carries the version it is written with.
    let own = Some(version(document))
        .filter(|version| super::is_project_row(collection, document, Some(&project)) && *version > 0);
    let version = match recorded(database, &project).or(own) {
        Some(version) => version,
        None => current(&platform, database, &project).await?,
    };
    let key = key(&platform, database, &project, version).await?;
    let iv = <[u8; 12]>::try_from(utopia_auth::random_bytes(12).as_slice()).map_err(|_| "IV is not 12 bytes.")?;
    Ok(seal(&key, &iv, plain, &project, version))
}

/// `Project\Keys::current()`: the key version a value of `project` encrypts with, its
/// `encryptionKeyVersion`. Only reads: a project's keys are created with the project, or by
/// the V25 migration for one made before project keys. The console, which has no
/// `projects` row, writes with version 1 once its key exists.
async fn current(platform: &Database, caller: &Database, project: &str) -> Result<u64, String> {
    if project == super::CONSOLE_PROJECT {
        let id = format!("{}-1", super::CONSOLE_PROJECT);
        // A key `caller` has unwrapped exists, so only the first value looks its row up.
        if unwrapped(&caller.downgrade(), &id).is_some() {
            return Ok(1);
        }
        let row = platform
            .authorization()
            .skip(platform.get_document("projectKeys", &id, vec![], false))
            .await
            .map_err(|e| format!("Project key {id} is not readable: {e}"))?;
        if row.is_empty() {
            return Err(format!("Project {project} has no encryption key version, refusing to encrypt."));
        }
        return Ok(1);
    }

    let row = platform
        .authorization()
        .skip(platform.find_one(
            "projects",
            vec![
                Query::equal("$sequence", [project]),
                utopia_database::Query::from(utopia_query::Query::select(["encryptionKeyVersion"])),
            ],
        ))
        .await
        .map_err(|e| format!("Project {project} is not readable: {e}"))?;
    if row.is_empty() {
        return Err(format!("Project {project} not found, refusing to encrypt."));
    }
    match version(&row) {
        0 => Err(format!("Project {project} has no encryption key version, refusing to encrypt.")),
        version => Ok(version),
    }
}

/// `Project\Keys::create()`, unless the version exists already: a version is never replaced.
/// Never run by a write: PHP makes keys on project creation and in the V25 migration, tests make theirs here.
pub async fn create(platform: &Database, project: &str, project_id: &str, version: u64) -> Result<(), String> {
    // `key()` keeps what it reads in a transaction, so a key that could still be rolled back is not made here.
    if platform.adapter().in_transaction() {
        return Err("A project key is not made in a transaction.".to_owned());
    }
    // 0 means the project has no key; the stored `version` is an `i64`.
    let stored = i64::try_from(version)
        .ok()
        .filter(|version| *version >= 1)
        .ok_or_else(|| "Project key versions start at 1.".to_owned())?;
    let key = Zeroizing::new(
        <[u8; 32]>::try_from(utopia_auth::random_bytes(32).as_slice()).map_err(|_| "Key is not 32 bytes.")?,
    );
    let context = format!("appwrite/project-key/1|{project}|{version}");
    let wrapper_version = crypto::WRAP_VERSION;
    let wrapped = crypto::wrap_project_key(&key, wrapper_version, &context)?;
    let mut row = Document::default();
    let text = |value: &str| utopia_database::Value::from(value);
    row.put("$id", text(&format!("{project}-{version}")));
    row.put("projectInternalId", text(project));
    row.put("projectId", text(project_id));
    row.put("version", utopia_database::Value::Int(stored));
    row.put("wrappedKey", text(&wrapped));
    row.put("wrapper", text(ENV_WRAPPER));
    row.put("wrapperVersion", text(wrapper_version));
    row.put("algorithm", text(ALGORITHM));
    row.put("status", text("active"));
    row.put("retiredAt", utopia_database::Value::Null);
    match platform.authorization().skip(platform.create_document("projectKeys", row)).await {
        Ok(_) => Ok(()),
        Err(e) if e.is_a(Kind::Duplicate) => Ok(()),
        Err(e) => Err(format!("Project key {project}-{version} is not writable: {e}")),
    }
}

/// `Project\Cipher::decrypt()` of the stored `fields` of `attribute` of `document` of `collection`,
/// read through `database`: the exact bytes of a value encrypted with the project key it names. Fails when the
/// owning project cannot be told, the value carries other fields, the key is another project's,
/// its row is missing or does not unwrap, or the value does not open under that key.
pub async fn decrypt(
    fields: &Map<String, Value>,
    database: &Database,
    collection: &str,
    document: &Document,
    attribute: &str,
) -> Result<Vec<u8>, String> {
    let platform = platform()?;

    // What `Owner::getProject()` and `Cipher::assertStoredAt()` refuse.
    if platform.namespace.is_empty() || collection.is_empty() || attribute.is_empty() {
        return Err(
            "An encrypted value needs a platform namespace, a collection and an attribute to find its project."
                .to_owned(),
        );
    }
    let (platform, on_platform) = handle(&platform, database).await?;
    let project = super::get_project(database, on_platform, collection, document).await?;
    if project.is_empty() {
        return Err(format!("No owning project for encrypted values of collection '{collection}'."));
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

    let key = key(&platform, database, &project, version).await?;
    crypto::open_with_project_key(&key, data, &iv, &tag)
        .ok_or_else(|| format!("Encrypted value of {name} does not decrypt with project key {key_id}."))
}

/// `Storage\Encryption::FIELDS`: the only fields of a file envelope wrapped by a project key.
const FILE_FIELDS: [&str; 2] = ["key", "projectKey"];

/// `Storage\Encryption::unwrap()`: the key of file `file_id`, sealed in its `envelope`
/// (`{key, projectKey}`) with the project key `projectKey` names, read from `platform`. `key` is
/// base64 of the IV, the sealed 32-byte key and the tag, with no additional authenticated data: it
/// opens for any file of the project. Fails with PHP's messages.
pub async fn file_key(
    platform: &Database,
    envelope: &Map<String, Value>,
    project_internal_id: &str,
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
    let named = envelope.get("projectKey").and_then(Value::as_str).unwrap_or_default();
    let (sequence, version) = named.split_once(':').unwrap_or((named, ""));
    let version = Some(version)
        .filter(|version| !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|version| version.parse::<u64>().ok());
    let Some(version) = version.filter(|_| sequence == project_internal_id) else {
        return Err(format!("Unable to unwrap the key of file {file_id}: it is not wrapped by a key of this project."));
    };

    let project_key = key(platform, platform, project_internal_id, version)
        .await
        .map_err(|e| format!("Unable to load the project key: {e}"))?;

    let failed = || format!("Unable to unwrap the key of file {file_id} with project key {named}.");
    let wrapped = envelope.get("key").and_then(Value::as_str).unwrap_or_default();
    let bytes = php_std::encoding::base64_decode(wrapped.as_bytes(), true)
        .filter(|bytes| bytes.len() == FILE_IV_LENGTH + FILE_KEY_LENGTH + FILE_TAG_LENGTH)
        .ok_or_else(failed)?;
    let (iv, rest) = bytes.split_at(FILE_IV_LENGTH);
    let (sealed, tag) = rest.split_at(FILE_KEY_LENGTH);
    crypto::open_bytes_with_project_key(
        &project_key,
        sealed.to_vec(),
        iv.try_into().expect("12 bytes"),
        tag.try_into().expect("16 bytes"),
    )
    .map(Zeroizing::new)
    .ok_or_else(failed)
}

/// `Storage\Encryption::wrap()`: the envelope of a new file key, sealed with the key of `project` read
/// from `platform`, at the version `project` was read with, else its row's. Fails with PHP's messages
/// when the project has no key; never falls back to the server key.
pub async fn new_file_key(platform: &Database, project: &Project) -> Result<Value, String> {
    let unreadable = |e: String| format!("Unable to load the project key: {e}");
    let project_internal_id = project.sequence.as_str();
    let version = match version(&project.document) {
        0 => current(platform, platform, project_internal_id).await.map_err(unreadable)?,
        version => version,
    };
    let project_key = key(platform, platform, project_internal_id, version).await.map_err(unreadable)?;
    let file_key = Zeroizing::new(
        <[u8; FILE_KEY_LENGTH]>::try_from(utopia_auth::random_bytes(FILE_KEY_LENGTH).as_slice())
            .map_err(|_| "Key is not 32 bytes.")?,
    );
    let iv = <[u8; FILE_IV_LENGTH]>::try_from(utopia_auth::random_bytes(FILE_IV_LENGTH).as_slice())
        .map_err(|_| "IV is not 12 bytes.")?;
    file_envelope(&project_key, &iv, &file_key, project_internal_id, version)
}

/// The envelope PHP stores for `file_key` sealed with `iv` and version `version` of `project`'s `key`.
fn file_envelope(
    key: &[u8; 32],
    iv: &[u8; FILE_IV_LENGTH],
    file_key: &[u8; FILE_KEY_LENGTH],
    project: &str,
    version: u64,
) -> Result<Value, String> {
    Ok(serde_json::json!({
        "key": crypto::wrap_key_iv(key, iv, file_key, "")?,
        "projectKey": format!("{project}:{version}"),
    }))
}

/// `Storage\Encryption`'s lengths of a wrapped file key.
const FILE_IV_LENGTH: usize = 12;
const FILE_KEY_LENGTH: usize = 32;
const FILE_TAG_LENGTH: usize = 16;

/// `Project\Cipher::bytes()`: hex of exactly `N` bytes, so a short GCM tag is never accepted.
fn bytes<const N: usize>(hex: &Value) -> Option<[u8; N]> {
    let hex = hex.as_str().filter(|hex| hex.len() == N * 2)?;
    hex::decode(hex).ok()?.try_into().ok()
}

/// `Project\Keys::get()` and `Project\Cipher::key()`: the unwrapped key of `version` of the
/// project `project_internal_id`, read from `platform` once in [`TTL`] for the handle `caller`.
async fn key(
    platform: &Database,
    caller: &Database,
    project_internal_id: &str,
    version: u64,
) -> Result<Zeroizing<[u8; 32]>, String> {
    let id = format!("{project_internal_id}-{version}");
    let caller = caller.downgrade();
    if let Some(key) = unwrapped(&caller, &id) {
        return Ok(key);
    }
    let stored = platform
        .authorization()
        .skip(platform.get_document("projectKeys", &id, vec![], false))
        .await
        .map_err(|e| format!("Project key {id} is not readable: {e}"))?;
    if stored.is_empty() {
        return Err(format!("Project key {id} not found."));
    }
    let row = Row::of(&stored);
    if row.wrapper != ENV_WRAPPER {
        return Err(format!("Project key {id} is wrapped by {}, not {ENV_WRAPPER}.", row.wrapper));
    }
    if row.algorithm != ALGORITHM {
        return Err(format!("Project key {id} is for {}, which this server does not support.", row.algorithm));
    }
    let context = format!("appwrite/project-key/1|{project_internal_id}|{version}");
    let key = crypto::unwrap_project_key(&row.wrapped_key, &row.wrapper_version, &context)?;
    let key = <[u8; 32]>::try_from(key.as_slice())
        .map(Zeroizing::new)
        .map_err(|_| format!("Project key {id} is not 32 bytes."))?;
    // In a transaction too: `create` makes none there, so what one reads was committed before.
    let kept = Unwrapped { key: key.clone(), expires: Instant::now() + TTL };
    let mut handles = UNWRAPPED.lock().unwrap_or_else(|e| e.into_inner());
    handles.entry(caller).or_default().insert(id, kept);
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str = include_str!("../../../../../tests/resources/encryption/project-key-vectors.json");
    const FILE_VECTORS: &str = include_str!("../../../../../tests/resources/encryption/file-key-vectors.json");

    /// For the key, IV, and plain text PHP used, the stored JSON is PHP's, byte for byte:
    /// the same fields, in the same order, with the same encoding.
    #[test]
    fn stores_every_php_vector_byte_for_byte() {
        let fixture: Value = serde_json::from_str(VECTORS).unwrap();
        let rows = fixture["projectKeys"].as_array().unwrap();
        let vectors = fixture["vectors"].as_array().unwrap();
        assert!(!vectors.is_empty());
        for vector in vectors {
            let text = |key: &str| vector[key].as_str().unwrap();
            let php = text("value");
            let named: Value = serde_json::from_str(php).unwrap();
            let version: u64 = named["key"].as_str().unwrap().rsplit_once(':').unwrap().1.parse().unwrap();
            let row = rows
                .iter()
                .find(|row| row["projectInternalId"] == vector["projectInternalId"] && row["version"] == version)
                .unwrap();
            let key: [u8; 32] = hex::decode(row["key"].as_str().unwrap()).unwrap().try_into().unwrap();
            let iv: [u8; 12] = hex::decode(text("iv")).unwrap().try_into().unwrap();
            let stored = seal(&key, &iv, text("plaintext").as_bytes(), text("projectInternalId"), version);
            assert_eq!(stored, php, "{}", text("name"));
        }
    }

    /// For the project key, IV and file key of each shared vector, the envelope is the vector's.
    #[test]
    fn wraps_every_file_key_vector_byte_for_byte() {
        let fixture: Value = serde_json::from_str(FILE_VECTORS).unwrap();
        let project_key = &fixture["projectKeys"][0];
        let key: [u8; 32] = hex::decode(project_key["key"].as_str().unwrap()).unwrap().try_into().unwrap();
        let vectors = fixture["vectors"].as_array().unwrap();
        assert!(!vectors.is_empty());
        for vector in vectors {
            let text = |key: &str| vector[key].as_str().unwrap();
            assert_eq!(vector["projectInternalId"], project_key["projectInternalId"]);
            let iv: [u8; 12] = hex::decode(text("iv")).unwrap().try_into().unwrap();
            let file_key: [u8; 32] = hex::decode(text("fileKey")).unwrap().try_into().unwrap();
            let envelope = file_envelope(&key, &iv, &file_key, text("projectInternalId"), 1).unwrap();
            assert_eq!(envelope, vector["envelope"], "{}", text("name"));
        }
    }

    /// Bytes that are not UTF-8 are sealed as they are, not as their lossy text.
    #[test]
    fn seals_bytes_as_they_are() {
        let key = [7u8; 32];
        let iv = [9u8; 12];
        let stored: Value = serde_json::from_str(&seal(&key, &iv, b"caf\xe9", "42", 1)).unwrap();
        let fields: Map<String, Value> = stored.as_object().unwrap().clone();
        let tag: [u8; 16] = hex::decode(fields["tag"].as_str().unwrap()).unwrap().try_into().unwrap();
        let plain = crypto::open_with_project_key(&key, fields["data"].as_str().unwrap(), &iv, &tag);
        assert_eq!(plain.as_deref(), Some(&b"caf\xe9"[..]));
    }

    #[test]
    fn only_empty_strings_and_json_are_empty() {
        for empty in ["", "[]", "{}"] {
            assert!(is_empty_value(empty), "{empty:?}");
        }
        for value in [" ", "[ ]", "0", "null", "{\"a\":1}"] {
            assert!(!is_empty_value(value), "{value:?}");
        }
    }
}
