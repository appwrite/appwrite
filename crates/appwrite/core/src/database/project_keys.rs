//! Reading values encrypted with a project key: the key rows of `projectKeys`
//! (`Appwrite\Encryption\Project\Keys`) and the project that owns a stored value
//! (`Appwrite\Encryption\Project\Cipher`).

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

/// `Cipher::CONSOLE`: the console project's internal id.
const CONSOLE: &str = "console";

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
/// collection or attribute.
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

    // What `Cipher::getProject()` and `Cipher::assertStoredAt()` refuse.
    let collection = document.collection();
    if platform.namespace.is_empty() || collection.is_empty() || attribute.is_empty() {
        return Err(
            "An encrypted value needs a platform namespace, a collection and an attribute to find its project."
                .to_owned(),
        );
    }
    let project = get_project(database, &platform.namespace, collection, document);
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

/// `Cipher::getProject()`: the internal id of the project owning a row of `collection` read through
/// `database`, told only by where the row lives; empty where PHP throws because it cannot be told.
fn get_project(database: &Database, platform_namespace: &str, collection: &str, document: &Document) -> String {
    if database.shared_tables() {
        let tenant = if database.tenant_per_document() { document.tenant() } else { Some(database.tenant()) };
        return tenant.map(|tenant| to_text(&tenant)).unwrap_or_default();
    }
    let namespace = database.namespace();
    if namespace == platform_namespace {
        return get_platform_project(collection, document);
    }
    // A project with tables of its own is in namespace `_<project internal id>`.
    namespace.strip_prefix('_').map(str::to_owned).unwrap_or_default()
}

/// `Cipher::getPlatformProject()`: the project a row of a platform collection belongs to.
fn get_platform_project(collection: &str, document: &Document) -> String {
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
