//! Reading values encrypted with a project key: the key rows of `projectKeys`
//! (`Appwrite\Encryption\Project\Keys`) and the project that owns a stored value
//! (`Appwrite\Encryption\Slot`).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Map, Value};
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

/// `Slot::CONSOLE`: the console project's internal id.
const CONSOLE: &str = "console";

/// The wrapper `Wrapper\Env` names on the rows it seals.
const ENV_WRAPPER: &str = "env";

/// `Project\Keys::ALGORITHM`: the only algorithm a key row may be for.
const ALGORITHM: &str = "aes-256-gcm";

/// `Project\Cipher::FIELDS`: the only fields a value naming a project key carries. A `key`
/// means AES-256-GCM with that key, so there is no `method` or `version`.
const FIELDS: [&str; 4] = ["data", "iv", "tag", "key"];

/// `Project\Cipher::METHOD`.
const METHOD: &str = "aes-256-gcm";

/// `Wrapper\Env`'s default master key version, the one new wraps use.
const WRAPPER_VERSION: &str = "3";

/// What encode and decode read about project keys, kept for the process (`Project\\KeyCache`), so a
/// write does not borrow a second platform connection while its transaction holds one: each key
/// version's row, wrapped, and each project's current version for [`VERSION_TTL`]. An unwrapped
/// key is never kept. Keyed by `{platform namespace}|{id}`.
#[derive(Clone)]
struct Row {
    wrapped_key: String,
    wrapper: String,
    wrapper_version: String,
    algorithm: String,
}

/// How long a project's current key version is kept: after a rotation elsewhere, this process
/// may write with the previous version for that long, which stays readable.
const VERSION_TTL: Duration = Duration::from_secs(60);

/// The most rows or versions kept; past it the cache starts over.
const CACHE_LIMIT: usize = 4096;

static ROWS: LazyLock<Mutex<HashMap<String, Row>>> = LazyLock::new(Default::default);
static VERSIONS: LazyLock<Mutex<HashMap<String, (u64, Instant)>>> = LazyLock::new(Default::default);

fn kept_version(platform: &Database, project: &str) -> Option<u64> {
    let versions = VERSIONS.lock().unwrap_or_else(|e| e.into_inner());
    versions
        .get(&format!("{}|{project}", platform.namespace()))
        .filter(|(_, read_at)| read_at.elapsed() < VERSION_TTL)
        .map(|(version, _)| *version)
}

fn keep_version(platform: &Database, project: &str, version: u64) {
    let mut versions = VERSIONS.lock().unwrap_or_else(|e| e.into_inner());
    if versions.len() >= CACHE_LIMIT {
        versions.clear();
    }
    versions.insert(format!("{}|{project}", platform.namespace()), (version, Instant::now()));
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

/// Whether `value` is empty, which the `encrypt` filter stores as it is, as it does null (see `filters.php`).
pub fn is_empty_value(value: &str) -> bool {
    matches!(value, "" | "[]" | "{}")
}

/// The stored JSON of a value encrypted with a project key, in `Project\Cipher::encrypt()`'s field order.
#[derive(Serialize)]
struct Stored<'a> {
    data: String,
    method: &'a str,
    iv: String,
    tag: String,
    version: &'a str,
    key: String,
}

/// The `encrypt` filter's encode: `Project\Cipher::encrypt()` of `plain`, the value of `attribute`
/// of `collection` in `document`, written through `database`, with the current key of the
/// project that owns it. Fails, writing nothing, when the project cannot be told or has no
/// usable key; never falls back to the server key.
pub async fn encrypt(
    plain: &str,
    database: &Database,
    document: &Document,
    attribute: &str,
    collection: &str,
) -> Result<String, String> {
    if is_empty_value(plain) {
        return Ok(plain.to_owned());
    }
    let (namespace, platform) = platform()?;
    // A platform write may hold the platform's pooled connection in a transaction: read its keys through it.
    let platform = if database.namespace() == namespace { database.clone() } else { platform };
    let collection = if collection.is_empty() { document.collection() } else { collection };

    if namespace.is_empty() || collection.is_empty() || attribute.is_empty() {
        return Err(
            "An encrypted value needs a platform namespace, a collection and an attribute to find its project."
                .to_owned(),
        );
    }
    let project = owner(database, &namespace, collection, document);
    if project.is_empty() {
        return Err(format!("No owning project for encrypted attribute '{attribute}' of collection '{collection}'."));
    }

    let version = current(&platform, &project, collection, document).await?;
    let key = key(&platform, &project, version).await?;
    let aad = format!("appwrite/1|{project}|{collection}|{attribute}");
    let (data, iv, tag) = crypto::seal_with_project_key(&key, plain, aad.as_bytes());
    let stored = Stored {
        data,
        method: METHOD,
        iv: hex::encode(iv),
        tag: hex::encode(tag),
        version: WRAPPER_VERSION,
        key: format!("{project}:{version}"),
    };
    serde_json::to_string(&stored).map_err(|e| e.to_string())
}

/// `Project\Keys::current()`: the key version a value of `project` encrypts with, its
/// `encryptionKeyVersion`. A project that has none yet gets version 1, created here; the console,
/// which has no `projects` row, always writes with version 1.
async fn current(platform: &Database, project: &str, collection: &str, document: &Document) -> Result<u64, String> {
    if project == CONSOLE {
        if kept_version(platform, CONSOLE).is_some() {
            return Ok(1);
        }
        let row = platform
            .authorization()
            .skip(platform.get_document("projectKeys", &format!("{CONSOLE}-1"), vec![], false))
            .await
            .map_err(|e| format!("Project key {CONSOLE}-1 is not readable: {e}"))?;
        if row.is_empty() {
            create_once(platform, CONSOLE, CONSOLE, 1).await?;
        }
        keep_version(platform, CONSOLE, 1);
        return Ok(1);
    }

    // The project's own row is being written: it carries the version.
    let writing = collection == "projects" && document.sequence().map(to_text).as_deref() == Some(project);
    if !writing && let Some(version) = kept_version(platform, project) {
        return Ok(version);
    }
    let row = if writing {
        document.clone()
    } else {
        platform
            .authorization()
            .skip(platform.find_one(
                "projects",
                vec![
                    Query::equal("$sequence", [project]),
                    utopia_database::Query::from(utopia_query::Query::select(["encryptionKeyVersion"])),
                ],
            ))
            .await
            .map_err(|e| format!("Project {project} is not readable: {e}"))?
    };
    if row.is_empty() {
        return Err(format!("Project {project} not found, refusing to encrypt."));
    }
    let version = row.get("encryptionKeyVersion").map(to_text).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    if version > 0 {
        keep_version(platform, project, version);
        return Ok(version);
    }

    create_once(platform, project, row.id(), 1).await?;
    keep_version(platform, project, 1);
    // The row being written cannot be changed from here; its next write through PHP records the version.
    if !writing {
        let mut update = Document::default();
        update.put("encryptionKeyVersion", utopia_database::Value::Int(1));
        platform
            .authorization()
            .skip(platform.update_document("projects", row.id(), update))
            .await
            .map_err(|e| format!("Project {project} key version is not writable: {e}"))?;
    }
    Ok(1)
}

/// `Project\Keys::create()`, unless a concurrent write already created the version: a version is
/// never replaced.
async fn create_once(platform: &Database, project: &str, project_id: &str, version: u64) -> Result<(), String> {
    let key = Zeroizing::new(
        <[u8; 32]>::try_from(utopia_auth::random_bytes(32).as_slice()).map_err(|_| "Key is not 32 bytes.")?,
    );
    let context = format!("appwrite/project-key/1|{project}|{version}");
    let wrapped = crypto::wrap_project_key(&key, WRAPPER_VERSION, &context)?;
    let mut row = Document::default();
    let text = |value: &str| utopia_database::Value::from(value);
    row.put("$id", text(&format!("{project}-{version}")));
    row.put("projectInternalId", text(project));
    row.put("projectId", text(project_id));
    row.put("version", utopia_database::Value::Int(version as i64));
    row.put("wrappedKey", text(&wrapped));
    row.put("wrapper", text(ENV_WRAPPER));
    row.put("wrapperVersion", text(WRAPPER_VERSION));
    row.put("algorithm", text(METHOD));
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
/// collection or attribute.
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

    // `Slot::of()`.
    if platform.namespace.is_empty() || collection.is_empty() || attribute.is_empty() {
        return Err(
            "An encrypted value needs a platform namespace, a collection and an attribute to find its project."
                .to_owned(),
        );
    }
    let project = owner(database, &platform.namespace, collection, document);
    if project.is_empty() {
        return Err(format!("No owning project for encrypted attribute '{attribute}' of collection '{collection}'."));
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

    let platform = (platform.open)().map_err(|e| format!("Project keys are not readable: {e}"))?;
    let key = key(&platform, &project, version).await?;
    let aad = format!("appwrite/1|{project}|{collection}|{attribute}");
    crypto::open_with_project_key(&key, data, &iv, &tag, aad.as_bytes())
        .ok_or_else(|| format!("Encrypted value of {name} does not decrypt with project key {key_id}."))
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
    let kept = format!("{}|{id}", platform.namespace());
    let cached = ROWS.lock().unwrap_or_else(|e| e.into_inner()).get(&kept).cloned();
    let row = match cached {
        Some(row) => row,
        None => {
            let stored = platform
                .authorization()
                .skip(platform.get_document("projectKeys", &id, vec![], false))
                .await
                .map_err(|e| format!("Project key {id} is not readable: {e}"))?;
            if stored.is_empty() {
                return Err(format!("Project key {id} not found."));
            }
            let text = |key: &str| stored.get(key).map(to_text).unwrap_or_default();
            let row = Row {
                wrapped_key: text("wrappedKey"),
                wrapper: text("wrapper"),
                wrapper_version: text("wrapperVersion"),
                algorithm: text("algorithm"),
            };
            let mut rows = ROWS.lock().unwrap_or_else(|e| e.into_inner());
            if rows.len() >= CACHE_LIMIT {
                rows.clear();
            }
            rows.insert(kept, row.clone());
            row
        }
    };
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

/// `Slot::project()`: the internal id of the project owning a row of `collection` read through
/// `database`, told only by where the row lives; empty when it cannot be told.
fn owner(database: &Database, platform_namespace: &str, collection: &str, document: &Document) -> String {
    if database.shared_tables() {
        let tenant = if database.tenant_per_document() { document.tenant() } else { Some(database.tenant()) };
        return tenant.map(|tenant| to_text(&tenant)).unwrap_or_default();
    }
    let namespace = database.namespace();
    if namespace == platform_namespace {
        return platform_owner(collection, document);
    }
    // A project with tables of its own is in namespace `_<project internal id>`.
    namespace.strip_prefix('_').map(str::to_owned).unwrap_or_default()
}

/// `Slot::platformProject()`: the project a row of a platform collection belongs to.
fn platform_owner(collection: &str, document: &Document) -> String {
    let text = |key: &str| document.get(key).map(to_text).unwrap_or_default();
    match collection {
        // The console's own users, and what signs them in.
        "users" | "tokens" | "authenticators" | "challenges" | "sessions" | "devices" | "identities"
        | "memberships" | "providers" => CONSOLE.to_owned(),
        "projects" => document.sequence().map(to_text).unwrap_or_default(),
        "schedules" | "webhooks" | "installations" => text("projectInternalId"),
        // Keys and transfers name the resource they act on; a project's are the only ones stored here.
        "keys" | "transfers" if text("resourceType") == "projects" => text("resourceInternalId"),
        _ => String::new(),
    }
}
