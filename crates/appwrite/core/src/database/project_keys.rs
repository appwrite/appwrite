//! Reading values encrypted with a project key: the key rows of `projectKeys`
//! (`Appwrite\Encryption\Project\Keys`) and the project that owns a stored value
//! (`Appwrite\Database\Factory::getProject()`).

use std::sync::{Arc, RwLock};

use serde::Serialize;
use serde_json::{Map, Value};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Kind, Query};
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

/// A `projectKeys` row's wrapped key and what it is wrapped with and for. Nothing is kept in
/// process memory: a kept version would outlive a rotation's switch, a kept row a re-wrap.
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

/// The platform database's namespace and a handle to it, or why there is none.
fn platform() -> Result<(String, Database), String> {
    let platform = PLATFORM
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| "Project keys are not readable: no platform database.".to_owned())?;
    let database = (platform.open)().map_err(|e| format!("Project keys are not readable: {e}"))?;
    Ok((platform.namespace.clone(), database))
}

/// The metadata naming the project a project database is for, by `$sequence`.
pub const SEQUENCE: &str = "projectSequence";
/// The metadata holding that project's `encryptionKeyVersion`, as the request read it.
pub const VERSION: &str = "encryptionKeyVersion";

/// The key version `database` records for `project`, when it is that project's database and the
/// project has a key: `Keys::current()`'s answer, without reading the `projects` row again. A
/// version 0 is not one: the project's first key is created and recorded by `current`.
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

/// Runs `work`, `platform`'s reads and writes, on the connection the transaction of `database`, the
/// request's, pinned, when both draw from one pool: a second checkout per encrypted value would
/// wait on connections held by concurrent requests waiting the same way.
async fn on_request_connection<F: std::future::Future>(platform: &Database, database: &Database, work: F) -> F::Output {
    type Handle = Pool<utopia_pools::Channel<Pooled>>;
    match platform.adapter().as_any().downcast_ref::<Handle>() {
        Some(handle) => handle.joining(&**database.adapter(), work).await,
        None => work.await,
    }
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

/// `Project\Cipher::encrypt()` of `plain` with `iv` and version `version` of `project`'s `key`,
/// bound to `collection`, `attribute` and row `id`: the exact JSON PHP stores.
#[allow(clippy::too_many_arguments)]
fn seal(
    key: &[u8; 32],
    iv: &[u8; 12],
    plain: &[u8],
    project: &str,
    collection: &str,
    attribute: &str,
    id: &str,
    version: u64,
) -> String {
    let aad = aad(project, collection, attribute, id);
    let (data, iv, tag) = crypto::seal_with_project_key_iv(key, iv, plain, aad.as_bytes());
    let stored = Stored { data, iv: hex::encode(iv), tag: hex::encode(tag), key: format!("{project}:{version}") };
    // Only ASCII strings: serde's JSON is `json_encode()`'s with `JSON_UNESCAPED_SLASHES`.
    serde_json::to_string(&stored).expect("strings serialize")
}

/// The `encrypt` filter's encode: `Project\Cipher::encrypt()` of `plain`, the value of `attribute`
/// of `collection` in `document`, written through `database`, with the current key of the
/// project that owns it. Fails, writing nothing, when the project cannot be told or has no
/// usable key; never falls back to the server key.
pub async fn encrypt(
    plain: &[u8],
    database: &Database,
    document: &Document,
    attribute: &str,
    collection: &str,
) -> Result<String, String> {
    let (namespace, opened) = platform()?;
    // A platform row reads its key and owner on the caller's handle, which may hold the pool's only connection.
    let on_platform = super::is_platform(database, &opened).await;
    let platform = if on_platform { database.clone() } else { opened };
    let collection = if collection.is_empty() { document.collection() } else { collection };

    if namespace.is_empty() || collection.is_empty() || attribute.is_empty() {
        return Err(
            "An encrypted value needs a platform namespace, a collection and an attribute to find its project."
                .to_owned(),
        );
    }
    let project = super::get_project(database, on_platform, collection, document).await?;
    if project.is_empty() {
        return Err(format!("No owning project for encrypted values of collection '{collection}'."));
    }
    // A value is bound to its row: a write that did not carry the row's `$id` fails closed.
    let id = document.id();
    if id.is_empty() {
        return Err("An encrypted value needs its project, collection, attribute and row $id.".to_owned());
    }

    // The project's own row carries the version it is written with.
    let own = Some(version(document)).filter(|version| collection == "projects" && *version > 0);
    let recorded = recorded(database, &project).or(own);
    let (version, key) = on_request_connection(&platform, database, async {
        let version = match recorded {
            Some(version) => version,
            None => current(&platform, &project).await?,
        };
        Ok::<_, String>((version, key(&platform, &project, version).await?))
    })
    .await?;
    let iv = <[u8; 12]>::try_from(utopia_auth::random_bytes(12).as_slice()).map_err(|_| "IV is not 12 bytes.")?;
    Ok(seal(&key, &iv, plain, &project, collection, attribute, id, version))
}

/// `Project\Keys::current()`: the key version a value of `project` encrypts with, its
/// `encryptionKeyVersion`. Only reads: a project's keys are created with the project, or by
/// the V25 migration for one made before project keys. The console, which has no
/// `projects` row, writes with version 1 once its key exists.
async fn current(platform: &Database, project: &str) -> Result<u64, String> {
    if project == super::CONSOLE_PROJECT {
        let id = format!("{}-1", super::CONSOLE_PROJECT);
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
/// What project creation and the V25 migration run; never run by a write.
pub async fn create(platform: &Database, project: &str, project_id: &str, version: u64) -> Result<(), String> {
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
    collection: &str,
) -> Result<Vec<u8>, String> {
    let platform = PLATFORM
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| "Project keys are not readable: no platform database.".to_owned())?;

    // What `Owner::getProject()` and `Cipher::assertStoredAt()` refuse.
    let collection = if collection.is_empty() { document.collection() } else { collection };
    if platform.namespace.is_empty() || collection.is_empty() || attribute.is_empty() {
        return Err(
            "An encrypted value needs a platform namespace, a collection and an attribute to find its project."
                .to_owned(),
        );
    }
    let opened = (platform.open)().map_err(|e| format!("Project keys are not readable: {e}"))?;
    // A platform row reads its key on the caller's handle, which may hold the pool's only connection.
    let on_platform = super::is_platform(database, &opened).await;
    let project = super::get_project(database, on_platform, collection, document).await?;
    if project.is_empty() {
        return Err(format!("No owning project for encrypted values of collection '{collection}'."));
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

    let platform = if on_platform { database } else { &opened };
    let key = on_request_connection(platform, database, key(platform, &project, version)).await?;
    let aad = aad(&project, collection, attribute, id);
    crypto::open_with_project_key(&key, data, &iv, &tag, aad.as_bytes())
        .ok_or_else(|| format!("Encrypted value of {name} does not decrypt with project key {key_id}."))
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
    // Read each time, never kept in process memory (rfc#49): a kept row would outlive a re-wrap.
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
    <[u8; 32]>::try_from(key.as_slice()).map(Zeroizing::new).map_err(|_| format!("Project key {id} is not 32 bytes."))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str = include_str!("../../../../../tests/resources/encryption/project-key-vectors.json");

    /// For the key, IV, plain text and slot PHP used, the stored JSON is PHP's, byte for byte:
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
            let stored = seal(
                &key,
                &iv,
                text("plaintext").as_bytes(),
                text("projectInternalId"),
                text("collection"),
                text("attribute"),
                text("id"),
                version,
            );
            assert_eq!(stored, php, "{}", text("name"));
        }
    }

    /// Bytes that are not UTF-8 are sealed as they are, not as their lossy text.
    #[test]
    fn seals_bytes_as_they_are() {
        let key = [7u8; 32];
        let iv = [9u8; 12];
        let stored: Value =
            serde_json::from_str(&seal(&key, &iv, b"caf\xe9", "42", "users", "secret", "row", 1)).unwrap();
        let fields: Map<String, Value> = stored.as_object().unwrap().clone();
        let tag: [u8; 16] = hex::decode(fields["tag"].as_str().unwrap()).unwrap().try_into().unwrap();
        let plain = crypto::open_with_project_key(
            &key,
            fields["data"].as_str().unwrap(),
            &iv,
            &tag,
            b"appwrite/1|42|users|secret|row",
        );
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
