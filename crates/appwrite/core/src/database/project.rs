//! Projects (platform collection `projects`) with their keys, platforms and webhooks.
//!
//! A project is needed on every request. It is read as PHP reads it
//! (`getDocument('projects', $id)` with authorization skipped; the
//! `subQueryKeys`, `subQueryPlatforms` and `subQueryWebhooks` filters load
//! its keys, platforms and webhooks), so it comes from the document cache
//! PHP shares. A small in-process map keyed by the cached document's
//! generation skips reading and decoding that entry while nothing changed.

use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lru::LruCache;
use php_std::json::Flags;
use php_std::value as php;
use serde_json::{Map, Value};
use utopia_database::adapter::pool::Pooled;
use utopia_database::database::METADATA;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, PermissionType};

use super::documents::{Attributes, entries, json_fields};
use super::loads::Loads;
use crate::Result;
use crate::error::{ErrorType, POOL_EXHAUSTED};
use crate::platform::DatabaseFailure;

/// The onboarding stages (`app/config/onboarding.json`).
pub const ONBOARDING: &[&str] = &[
    "project.createWebPlatform",
    "project.createAndroidPlatform",
    "project.createApplePlatform",
    "project.createWindowsPlatform",
    "project.createLinuxPlatform",
    "project.createKey",
    "organization.createProjectKey",
    "cli.install",
    "mcp.install",
    "app.request",
    "users.create",
    "account.create",
    "account.createAnonymousSession",
    "teams.create",
    "tablesDB.create",
    "tablesDB.createTable",
    "tablesDB.createRow",
    "documentsDB.create",
    "documentsDB.createCollection",
    "documentsDB.createDocument",
    "vectorsDB.create",
    "vectorsDB.createCollection",
    "vectorsDB.createDocument",
    "databases.create",
    "databases.createCollection",
    "databases.createDocument",
    "mysql.create",
    "postgresql.create",
    "mongo.create",
    "storage.createBucket",
    "storage.createFile",
    "functions.create",
    "functions.createDeployment",
    "functions.createTemplateDeployment",
    "functions.createVcsDeployment",
    "functions.updateFunctionDeployment",
    "messaging.createTopic",
    "messaging.createMailgunProvider",
    "messaging.createSendgridProvider",
    "messaging.createSesProvider",
    "messaging.createResendProvider",
    "messaging.createSmtpProvider",
    "messaging.createSMTPProvider",
    "messaging.createBirdEmailProvider",
    "messaging.createMsg91Provider",
    "messaging.createTelesignProvider",
    "messaging.createTextmagicProvider",
    "messaging.createTelnyxProvider",
    "messaging.createTwilioProvider",
    "messaging.createVonageProvider",
    "messaging.createBirdSMSProvider",
    "messaging.createFcmProvider",
    "messaging.createFCMProvider",
    "messaging.createApnsProvider",
    "messaging.createAPNSProvider",
    "sites.create",
    "sites.createDeployment",
    "sites.createTemplateDeployment",
    "sites.createVcsDeployment",
    "sites.updateSiteDeployment",
    "videos.create",
    "project.createVideoProfile",
    "videos.createRendition",
    "videos.createCaption",
    "videos.getTimeline",
    "videos.getHlsManifest",
    "videos.getDashManifest",
    "videos.getCmafHlsManifest",
    "videos.getCmafDashManifest",
    "analytics.createProperty",
    "analytics.createEvent",
    "monitors.createHttpMonitor",
    "monitors.createDnsMonitor",
    "monitors.createTcpMonitor",
    "monitors.createSmtpMonitor",
    "monitors.createUsageMonitor",
    "reviews.createRepository",
    "reviews.updateInstallation",
];

/// A project API key (`keys` with `resourceType = projects`).
#[derive(Debug, Clone)]
pub struct Key {
    pub id: String,
    pub sequence: String,
    pub name: String,
    pub scopes: Vec<String>,
    /// Decrypted secret (`standard_<hex>`).
    pub secret: String,
    pub expire: Option<Timestamp>,
    pub accessed_at: Option<Timestamp>,
    pub sdks: Vec<utopia_database::Value>,
}

impl Key {
    pub(crate) fn with_new_sdk(&self, sdk: &str) -> Option<utopia_database::Value> {
        let sdk = utopia_database::Value::from(sdk);
        if self.sdks.contains(&sdk) {
            return None;
        }
        Some(utopia_database::value::list(self.sdks.iter().cloned().chain([sdk])))
    }
}

impl From<&Document> for Key {
    fn from(k: &Document) -> Self {
        Key {
            id: k.id().to_owned(),
            sequence: k.sequence_text(),
            name: k.string_or_empty("name"),
            scopes: k.strings("scopes"),
            secret: k.string_or_empty("secret"),
            expire: k.datetime("expire"),
            accessed_at: k.datetime("accessedAt"),
            sdks: entries(k, "sdks"),
        }
    }
}

/// The keys a user (account keys) or a team (organization keys) owns: the
/// `subQueryAccountKeys` / `subQueryOrganizationKeys` filters' query, with
/// authorization skipped. `resource_type` is `users` or `teams`.
pub async fn owned_keys(platform: &Database, resource_type: &str, internal_id: &str) -> Result<Vec<Key>> {
    let authorization = platform.authorization();
    let documents = authorization
        .skip(platform.find(
            "keys",
            vec![
                utopia_database::Query::equal("resourceType", [resource_type]),
                utopia_database::Query::equal("resourceInternalId", [internal_id]),
                utopia_database::Query::limit(super::filters::LIMIT_SUBQUERY),
            ],
            PermissionType::Read,
        ))
        .await?;
    Ok(documents.iter().map(Key::from).collect())
}

/// A client platform (only what CORS, origin and integrity checks need).
#[derive(Debug, Clone)]
pub struct Platform {
    pub id: String,
    pub kind: String,
    pub hostname: String,
    pub key: String,
    /// Android signing certificate fingerprints (passkey origins).
    pub fingerprints: Vec<String>,
    /// `integrity.provider`: who vouches for its clients. The provider's secrets beside it stay in
    /// [`Project::document`].
    pub integrity: Option<String>,
}

/// A webhook (only what event fan-out needs).
#[derive(Debug, Clone)]
pub struct Webhook {
    pub enabled: bool,
    pub events: Vec<String>,
}

/// A project document.
#[derive(Debug, Clone)]
pub struct Project {
    pub id: String,
    /// `$sequence` as PHP sees it (a string; `console` for the console project).
    pub sequence: String,
    pub name: String,
    pub database: String,
    pub region: String,
    pub team_id: Option<String>,
    pub team_internal_id: String,
    /// `parentInternalId`: the project an environment belongs to (Cloud), `None` otherwise.
    pub parent_internal_id: Option<String>,
    pub permissions: Vec<String>,
    pub created_at: Option<Timestamp>,
    pub accessed_at: Option<Timestamp>,
    pub services: Value,
    pub apis: Value,
    pub auths: Value,
    pub onboarding: Option<Map<String, Value>>,
    pub keys: Vec<Key>,
    pub platforms: Vec<Platform>,
    pub webhooks: Vec<Webhook>,
    /// `oAuthProviders` (`<provider>Enabled`, `<provider>Appid`, ...).
    pub oauth_providers: Value,
    /// `url`.
    pub url: String,
    /// `authWhitelistEmails` and `authWhitelistIPs` (console sign-up).
    pub auth_whitelist_emails: Vec<String>,
    pub auth_whitelist_ips: Vec<String>,
    /// The custom SMTP server (`smtp`), `[]` when unset.
    pub smtp: Value,
    /// Custom email and SMS templates (`templates`), `[]` when unset.
    pub templates: Value,
    /// `smtpBaseTemplate`.
    pub smtp_base_template: Option<String>,
    /// The document as read, for the attributes only an edition built on CE reads (Cloud's
    /// `blocks`, `status`, `parentId`); empty for the console and an unknown project.
    pub document: Document,
}

impl Project {
    pub const CONSOLE: &'static str = "console";

    pub fn is_console(&self) -> bool {
        self.id == Self::CONSOLE
    }

    /// The tenant of the project's rows under shared tables: its sequence, as the adapter
    /// stores one (an integer on the SQL adapters, the UUID itself on MongoDB).
    pub fn tenant(&self) -> utopia_database::Value {
        match self.sequence.parse::<i64>() {
            Ok(sequence) => utopia_database::Value::Int(sequence),
            Err(_) if self.sequence.is_empty() => utopia_database::Value::Int(0),
            Err(_) => utopia_database::Value::from(self.sequence.as_str()),
        }
    }

    /// The console project (`app/config/console.php`).
    pub fn console(region: &str) -> Self {
        let enabled = |name: &str, default: &str| utopia_system::env_or(name, default) == "enabled";
        let mut auths = Map::new();
        for key in [
            "membershipsUserName",
            "membershipsUserEmail",
            "membershipsMfa",
            "membershipsUserId",
            "membershipsUserPhone",
            "membershipsUserAccessedAt",
        ] {
            auths.insert(key.into(), Value::Bool(true));
        }
        auths.insert("mockNumbers".into(), Value::Array(Vec::new()));
        auths.insert("invites".into(), Value::Bool(enabled("_APP_CONSOLE_INVITES", "enabled")));
        auths
            .insert("limit".into(), Value::from(if enabled("_APP_CONSOLE_WHITELIST_ROOT", "enabled") { 1 } else { 0 }));
        auths.insert("duration".into(), Value::from(31_536_000));
        auths.insert("sessionAlerts".into(), Value::Bool(enabled("_APP_CONSOLE_SESSION_ALERTS", "disabled")));
        for key in ["disposableEmails", "canonicalEmails", "freeEmails", "corporateEmails"] {
            auths.insert(key.into(), Value::Bool(false));
        }
        auths.insert("invalidateSessions".into(), Value::Bool(true));
        auths.insert("qr".into(), Value::Bool(false));
        // `PasskeyConsole::getAuths($platform['consoleUrl'], _APP_CONSOLE_PASSKEY_ORIGINS)`.
        let domain = utopia_system::env_or("_APP_DOMAIN", "localhost").into_owned();
        let console_domain = utopia_system::env_or("_APP_CONSOLE_DOMAIN", &domain).into_owned();
        let scheme = if utopia_system::env("_APP_OPTIONS_FORCE_HTTPS").as_deref() == Some("disabled") {
            "http"
        } else {
            "https"
        };
        let console_url = utopia_system::env_or("_APP_CONSOLE_URL", &format!("{scheme}://{console_domain}"))
            .trim_end_matches('/')
            .to_owned();
        let (passkey, rp_id, origins) =
            console_passkeys(&console_url, &utopia_system::env_or("_APP_CONSOLE_PASSKEY_ORIGINS", ""));
        auths.insert("passkey".into(), Value::Bool(passkey));
        auths.insert("passkeyRpId".into(), Value::String(rp_id));
        auths.insert("passkeyOrigins".into(), Value::Array(origins.into_iter().map(Value::String).collect()));
        let split = |name: &str| -> Vec<String> {
            utopia_system::env(name).map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default()
        };
        let mut oauth = Map::new();
        for (provider, secret, app) in [
            ("github", "_APP_CONSOLE_GITHUB_SECRET", "_APP_CONSOLE_GITHUB_APP_ID"),
            ("gitlab", "_APP_CONSOLE_GITLAB_SECRET", "_APP_CONSOLE_GITLAB_APP_ID"),
            ("bitbucket", "_APP_CONSOLE_BITBUCKET_SECRET", "_APP_CONSOLE_BITBUCKET_APP_ID"),
            ("google", "_APP_CONSOLE_GOOGLE_SECRET", "_APP_CONSOLE_GOOGLE_APP_ID"),
            ("chatgpt", "_APP_CONSOLE_CHATGPT_SECRET", "_APP_CONSOLE_CHATGPT_APP_ID"),
        ] {
            let mut secret = utopia_system::env_or(secret, "").into_owned();
            if provider == "gitlab" && !secret.is_empty() {
                let mut gitlab = Map::new();
                gitlab.insert("clientSecret".into(), Value::String(secret));
                gitlab.insert(
                    "endpoint".into(),
                    Value::String(
                        utopia_system::env_or("_APP_CONSOLE_GITLAB_ENDPOINT", "https://gitlab.com").into_owned(),
                    ),
                );
                secret = php_std::json::to_string(&Value::Object(gitlab), Flags::UNESCAPED_UNICODE)
                    .unwrap_or_else(|_| "{}".to_owned());
            }
            oauth.insert(format!("{provider}Enabled"), Value::Bool(true));
            oauth.insert(format!("{provider}Secret"), Value::String(secret));
            oauth.insert(format!("{provider}Appid"), Value::String(utopia_system::env_or(app, "").into_owned()));
        }
        Self {
            id: Self::CONSOLE.into(),
            sequence: Self::CONSOLE.into(),
            name: "Appwrite".into(),
            database: String::new(),
            region: region.to_owned(),
            team_id: None,
            team_internal_id: String::new(),
            parent_internal_id: None,
            permissions: Vec::new(),
            created_at: None,
            accessed_at: None,
            services: Value::Array(Vec::new()),
            apis: Value::Array(Vec::new()),
            auths: Value::Object(auths),
            onboarding: Some(Map::new()),
            keys: Vec::new(),
            platforms: vec![Platform {
                id: String::new(),
                kind: "web".into(),
                hostname: "localhost".into(),
                key: String::new(),
                fingerprints: Vec::new(),
                integrity: None,
            }],
            webhooks: Vec::new(),
            oauth_providers: Value::Object(oauth),
            url: String::new(),
            auth_whitelist_emails: split("_APP_CONSOLE_WHITELIST_EMAILS"),
            auth_whitelist_ips: split("_APP_CONSOLE_WHITELIST_IPS"),
            smtp: Value::Array(Vec::new()),
            templates: Value::Array(Vec::new()),
            smtp_base_template: Some(crate::mail::BRANDED.to_owned()),
            document: Document::default(),
        }
    }

    /// `oAuthProviders[key] ?? false`, truthy.
    pub fn oauth_flag(&self, key: &str) -> bool {
        self.oauth_providers.get(key).is_some_and(php::truthy)
    }

    /// `auths[key]`.
    pub fn auth(&self, key: &str) -> Option<&Value> {
        self.auths.get(key)
    }

    /// `auths[key] ?? default` cast to bool.
    pub fn auth_bool(&self, key: &str, default: bool) -> bool {
        match self.auth(key) {
            Some(Value::Null) | None => default,
            Some(v) => php::truthy(v),
        }
    }

    /// `auths[key] ?? []`: the strings of a list (a deny list).
    pub fn auth_strings(&self, key: &str) -> Vec<String> {
        match self.auth(key) {
            Some(Value::Array(items)) => items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            Some(Value::Object(items)) => items.values().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            _ => Vec::new(),
        }
    }

    /// `auths[key] ?? default` as an integer.
    pub fn auth_int(&self, key: &str, default: i64) -> i64 {
        match self.auth(key) {
            Some(Value::Number(n)) => n.as_i64().unwrap_or(default),
            Some(Value::String(s)) => s.parse().unwrap_or(default),
            Some(Value::Bool(b)) => i64::from(*b),
            _ => default,
        }
    }

    /// Whether `services[namespace]` is present and falsy.
    pub fn service_disabled(&self, namespace: &str) -> bool {
        match self.services.get(namespace) {
            Some(v) => !php::truthy(v),
            None => false,
        }
    }

    /// Whether `apis[api]` is present and falsy.
    pub fn api_disabled(&self, api: &str) -> bool {
        match self.apis.get(api) {
            Some(v) => !php::truthy(v),
            None => false,
        }
    }

    /// The empty document PHP returns for an unknown project.
    pub fn empty() -> Self {
        let mut p = Self::console("default");
        p.id = String::new();
        p.sequence = String::new();
        p.name = String::new();
        p.platforms = Vec::new();
        p.auths = Value::Array(Vec::new());
        p
    }

    /// Roles granted `read` on the project document (`getRead()`).
    pub fn read_roles(&self) -> Vec<String> {
        let mut document = Document::default();
        let _ = document.set(
            "$permissions",
            utopia_database::value::list(self.permissions.iter().map(|p| utopia_database::Value::from(p.as_str()))),
        );
        document.permissions_by_type(PermissionType::Read).unwrap_or_default()
    }

    /// The project in queue messages (PHP's `ProjectContext::toArray()`):
    /// its main fields, the ones that name an environment and its readers, the empty ones left out.
    pub fn message_payload(&self) -> Value {
        let created = self.created_at.map(|d| d.format_tz()).unwrap_or_default();
        let parent_id = self.document.string_or_empty("parentId");
        let environment_id = self.document.string_or_empty("environmentId");
        let fields = [
            ("$id", self.id.as_str()),
            ("$sequence", self.sequence.as_str()),
            ("teamId", self.team_id.as_deref().unwrap_or("")),
            ("teamInternalId", self.team_internal_id.as_str()),
            ("$createdAt", created.as_str()),
            ("region", self.region.as_str()),
            ("database", self.database.as_str()),
            ("parentInternalId", self.parent_internal_id.as_deref().unwrap_or("")),
            ("parentId", parent_id.as_str()),
            ("environmentId", environment_id.as_str()),
        ];
        let mut payload: Map<String, Value> = fields
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (k.to_owned(), Value::String(v.to_owned())))
            .collect();
        let readers = self.read_roles();
        if !readers.is_empty() {
            payload.insert("readPermissions".to_owned(), readers.into());
        }
        Value::Object(payload)
    }

    /// The project in usage messages.
    pub fn trimmed_payload(&self) -> Value {
        let mut m = Map::new();
        m.insert("$id".into(), Value::String(self.id.clone()));
        m.insert("$sequence".into(), Value::String(self.sequence.clone()));
        m.insert("database".into(), Value::String(self.database.clone()));
        Value::Object(m)
    }
}

impl From<&Document> for Project {
    fn from(d: &Document) -> Self {
        let json_or_empty = |key: &str| d.json(key).unwrap_or(Value::Array(Vec::new()));
        Project {
            id: d.id().to_owned(),
            sequence: super::documents::sequence_text(d),
            name: d.string_or_empty("name"),
            database: d.string_or_empty("database"),
            region: d.string("region").unwrap_or_else(|| "default".to_owned()),
            team_id: d.string("teamId"),
            team_internal_id: d.string_or_empty("teamInternalId"),
            parent_internal_id: d.string("parentInternalId"),
            permissions: d.permissions().unwrap_or_default(),
            created_at: d.datetime("$createdAt"),
            accessed_at: d.datetime("accessedAt"),
            services: json_or_empty("services"),
            apis: json_or_empty("apis"),
            auths: json_or_empty("auths"),
            onboarding: match d.get("onboarding") {
                // PHP: `getAttribute('onboarding', [])`, whose default also replaces a null.
                None | Some(utopia_database::Value::Null) => Some(Map::new()),
                Some(_) => json_fields(d, "onboarding"),
            },
            keys: d.nested("keys").into_iter().map(Key::from).collect(),
            platforms: d
                .nested("platforms")
                .into_iter()
                .map(|p| Platform {
                    id: p.id().to_owned(),
                    kind: p.string_or_empty("type"),
                    hostname: p.string_or_empty("hostname"),
                    key: p.string_or_empty("key"),
                    fingerprints: p.strings("fingerprints"),
                    integrity: p.json("integrity").and_then(|i| i.get("provider")?.as_str().map(str::to_owned)),
                })
                .collect(),
            webhooks: d
                .nested("webhooks")
                .into_iter()
                .map(|w| Webhook { enabled: w.boolean("enabled") == Some(true), events: w.strings("events") })
                .collect(),
            oauth_providers: json_or_empty("oAuthProviders"),
            url: d.string_or_empty("url"),
            auth_whitelist_emails: d.strings("authWhitelistEmails"),
            auth_whitelist_ips: d.strings("authWhitelistIPs"),
            smtp: json_or_empty("smtp"),
            templates: json_or_empty("templates"),
            smtp_base_template: d.string("smtpBaseTemplate"),
            document: d.clone(),
        }
    }
}

/// `Appwrite\Auth\Passkey\Console::getAuths($url, $origins)`: whether the
/// console signs in with passkeys, its relying party ID and its origins.
fn console_passkeys(url: &str, origins: &str) -> (bool, String, Vec<String>) {
    let rp_id = crate::network::url_host(url).unwrap_or_default();
    let mut normalized: Vec<String> = Vec::new();
    let valid = rp_id == "localhost" || utopia_domains::validator::registrable_domain(&rp_id);
    if valid {
        let origin = utopia_auth::passkeys::Origin::new(rp_id.clone());
        for candidate in std::iter::once(url).chain(origins.split(',')) {
            if let Some(value) = origin.normalize(candidate.trim().as_bytes())
                && !normalized.contains(&value)
            {
                normalized.push(value);
            }
        }
    }
    let rp_id = if normalized.is_empty() { String::new() } else { rp_id };
    (!normalized.is_empty(), rp_id, normalized)
}

/// `$authorization->skip(fn () => $dbForPlatform->getDocument('projects', $projectId))`.
pub async fn load(platform: &Database, id: &str) -> Result<Option<Project>> {
    let authorization = platform.authorization();
    let document = authorization.skip(platform.get_document("projects", id, Vec::new(), false)).await?;
    Ok(if document.is_empty() { None } else { Some(Project::from(&document)) })
}

/// `Platform::mapDeprecatedType`.
pub fn map_platform_type(kind: &str) -> String {
    match kind {
        "flutter-web" | "unity" => "web",
        "flutter-ios" | "flutter-macos" | "apple-ios" | "apple-macos" | "apple-watchos" | "apple-tvos"
        | "react-native-ios" => "apple",
        "flutter-android" | "react-native-android" => "android",
        "flutter-windows" => "windows",
        "flutter-linux" => "linux",
        other => other,
    }
    .to_owned()
}

const L1_MAX_AGE: Duration = Duration::from_secs(30);
const L1_MAX_ENTRIES: usize = 10_000;

type ConnectionPool = utopia_pools::Pool<Pooled, utopia_pools::Channel<Pooled>>;

/// In-process entry: generation seen, load time, project.
type L1Entry = (String, Instant, Arc<Project>);

/// Project lookups through the document cache, with an in-process map
/// ordered by load time.
pub struct ProjectStore {
    l1: Mutex<LruCache<String, L1Entry>>,
    loads: Loads<Result<Option<Arc<Project>>>>,
    /// The platform's connections, whose timeout bounds a request's wait.
    pool: Option<ConnectionPool>,
    console: Arc<Project>,
}

impl ProjectStore {
    pub fn new(region: &str) -> Self {
        Self::with_console(Project::console(region))
    }

    fn with_console(console: Project) -> Self {
        // Check only at store startup. Unknown project requests also build a Console template.
        if let Some(settings) = console.oauth_providers.as_object() {
            for (name, value) in settings {
                let Some(provider) = name.strip_suffix("Appid") else { continue };
                let secret = settings.get(&format!("{provider}Secret")).and_then(Value::as_str);
                if value.as_str().is_some_and(|id| !id.is_empty()) && secret.is_none_or(str::is_empty) {
                    tracing::error!(provider, "Console OAuth2 provider has an app ID but no secret");
                }
            }
        }
        let capacity = NonZeroUsize::new(L1_MAX_ENTRIES).unwrap_or(NonZeroUsize::MIN);
        Self {
            l1: Mutex::new(LruCache::new(capacity)),
            // Each request has its own time to wait for a connection, so another's end is not its own.
            loads: Loads::new(|answer| {
                answer.as_ref().is_err_and(|e| e.database_failure() == Some(DatabaseFailure::PoolExhausted))
            }),
            pool: None,
            console: Arc::new(console),
        }
    }

    /// The store with the platform's `pool`, without which requests share no load.
    pub fn with_pool(mut self, pool: ConnectionPool) -> Self {
        self.pool = Some(pool);
        self
    }

    pub fn console(&self) -> Arc<Project> {
        self.console.clone()
    }

    /// Fetches a project by id (`None` when it does not exist). Requests that need the same
    /// project at once share its load, keys, platforms and webhooks included ([`Loads`]).
    pub async fn get(&self, platform: &Database, id: &str) -> Result<Option<Arc<Project>>> {
        if id.is_empty() || id == Project::CONSOLE {
            return Ok(Some(self.console.clone()));
        }
        let (_, document_key) = platform.cache_base_keys("projects", Some(id)).await?;
        // The generation is read before the document: a purge in between
        // changes it, so the copy kept below is never taken for current.
        let generation = match platform.cache().lease(&document_key).await {
            Ok(generation) if !generation.is_empty() => Some(generation),
            // A cache that keeps no versions (shadow mode's read-only one) cannot tell a
            // purge from the copy kept, so none is kept.
            Ok(_) => None,
            Err(e) => {
                tracing::warn!(error = %e, "project cache lookup failed");
                None
            }
        };
        if let Some(generation) = &generation
            && let Some(hit) = self.l1_get(id, generation)
        {
            return Ok(Some(hit));
        }
        let load = async {
            let project = load(platform, id).await?.map(Arc::new);
            if let (Some(generation), Some(project)) = (&generation, &project) {
                self.l1_put(id, generation, project.clone());
            }
            Ok(project)
        };
        // A dry run records what its own load does to the cache.
        let Some(pool) = self.pool.as_ref().filter(|_| crate::shadow::dry_run().is_none()) else {
            return load.await;
        };
        // The platform is read from its primary. A replica's answer must not be shared: a caller may
        // be bound to the primary.
        let kept = || self.l1_get(id, generation.as_deref()?).map(|project| Ok(Some(project)));
        // Waiting for the loads of others, for their reads of the same document and for connections
        // ends here.
        let deadline = Instant::now() + Duration::from_secs_f64(pool.timeout().min(1e9)) * 2;
        // A shared load cannot use a read started before the other callers arrived.
        let load = utopia_cache::ReadAhead::scope(load);
        utopia_pools::until(deadline, async {
            let definition = if utopia_cache::ReadAhead::active() {
                Some(platform.cache_base_keys(METADATA, Some("projects")).await?.1)
            } else {
                None
            };
            let answer = self.loads.share(id, deadline, kept, load).await;
            // A fill in the shared load cannot clear an earlier miss in this caller's scope.
            // Discard both reads even if the load failed after filling only the definition.
            if let Some(definition) = definition {
                let cache = platform.cache();
                cache.forget_ahead(&definition);
                cache.forget_ahead(&document_key);
            }
            answer.unwrap_or_else(|| Err(waited()))
        })
        .await
    }

    /// The copy of project `id` kept in process, whatever its generation and age: a guess at
    /// the project, for reads started before [`ProjectStore::get`] confirms it.
    pub fn peek(&self, id: &str) -> Option<Arc<Project>> {
        if id.is_empty() || id == Project::CONSOLE {
            return Some(self.console.clone());
        }
        let l1 = self.l1.lock().ok()?;
        l1.peek(id).map(|(_, _, project)| project.clone())
    }

    fn l1_get(&self, id: &str, generation: &str) -> Option<Arc<Project>> {
        let mut l1 = self.l1.lock().ok()?;
        expire(&mut l1, Instant::now());
        let (generation_seen, _, project) = l1.peek(id)?;
        (generation_seen == generation).then(|| project.clone())
    }

    fn l1_put(&self, id: &str, generation: &str, project: Arc<Project>) {
        if let Ok(mut l1) = self.l1.lock() {
            let now = Instant::now();
            expire(&mut l1, now);
            l1.put(id.to_owned(), (generation.to_owned(), now, project));
        }
    }

    /// Drops the in-process entry (after Rust writes the project).
    pub fn forget(&self, id: &str) {
        if let Ok(mut l1) = self.l1.lock() {
            l1.pop(id);
        }
    }

    /// The number of in-process entries.
    #[cfg(test)]
    fn l1_len(&self) -> usize {
        self.l1.lock().map(|l1| l1.len()).unwrap_or_default()
    }
}

/// The error of a request that waited for the loads of others until its deadline: answered as a wait
/// for a connection is, and logged apart from it.
fn waited() -> crate::Error {
    tracing::warn!("shared project load wait timed out");
    crate::Error::with_code(ErrorType::Custom(&POOL_EXHAUSTED), "Shared project load wait timed out", 500)
}

/// Drops the entries loaded [`L1_MAX_AGE`] or longer before `now`: the oldest
/// ones, as entries are kept in load order.
fn expire(l1: &mut LruCache<String, L1Entry>, now: Instant) {
    while let Some((_, (_, at, _))) = l1.peek_lru()
        && now.saturating_duration_since(*at) >= L1_MAX_AGE
    {
        l1.pop_lru();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_console_provider_logs_once_at_store_startup_without_credentials() {
        #[derive(Clone, Default)]
        struct Captured(Arc<Mutex<Vec<u8>>>);

        impl std::io::Write for Captured {
            fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buffer);
                Ok(buffer.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let output = Captured::default();
        let writer = output.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        tracing::subscriber::with_default(subscriber, || {
            let mut console = Project::console("default");
            console.oauth_providers = serde_json::json!({
                "githubAppid": "fixture-id", "githubSecret": "",
                "googleAppid": "fixture-id", "googleSecret": "fixture-secret",
                "gitlabAppid": "", "gitlabSecret": "",
            });
            let store = ProjectStore::with_console(console);
            for _ in 0..2 {
                let _ = store.console();
                let _ = Project::empty();
            }
        });
        let log = String::from_utf8(output.0.lock().unwrap().clone()).unwrap();
        assert_eq!(log.lines().count(), 1);
        assert!(log.contains("ERROR") && log.contains("github"));
        assert!(!log.contains("fixture"));
    }

    #[test]
    fn the_l1_drops_entries_past_their_max_age() {
        let store = ProjectStore::new("default");
        let project = Arc::new(Project::empty());
        let loaded = Instant::now() - L1_MAX_AGE;
        store.l1.lock().unwrap().put("old".to_owned(), ("g".to_owned(), loaded, project.clone()));
        store.l1_put("new", "g", project);
        assert_eq!(store.l1_len(), 1);
        assert!(store.l1_get("old", "g").is_none());
        assert!(store.l1_get("new", "g").is_some());
        assert!(store.l1_get("new", "other generation").is_none());
    }

    #[test]
    fn a_full_l1_drops_the_entry_loaded_first() {
        let store = ProjectStore::new("default");
        let project = Arc::new(Project::empty());
        for i in 0..=L1_MAX_ENTRIES {
            store.l1_put(&format!("p{i}"), "g", project.clone());
        }
        assert_eq!(store.l1_len(), L1_MAX_ENTRIES);
        assert!(store.l1_get("p0", "g").is_none());
        assert!(store.l1_get("p1", "g").is_some());
        assert!(store.l1_get(&format!("p{L1_MAX_ENTRIES}"), "g").is_some());
    }

    #[test]
    fn reads_a_project_document() {
        let mut key = Document::default();
        key.put("$id", "key".into());
        key.put("$sequence", "7".into());
        key.put("secret", "standard_00".into());
        let sdks = vec![utopia_database::Value::Int(7), "php".into()];
        key.put("sdks", utopia_database::value::list(sdks.clone()));
        key.put("scopes", utopia_database::value::list(["users.read".into()]));
        let mut platform = Document::default();
        platform.put("type", "flutter-ios".into());
        platform.put("hostname", "example.com".into());
        let mut project = Document::default();
        project.put("$id", "p1".into());
        project.put("$sequence", "42".into());
        project.put("$createdAt", "2025-03-04T10:11:12.345+00:00".into());
        project.set("$permissions", utopia_database::value::list([r#"read("team:t")"#.into()])).unwrap();
        project.put("keys", utopia_database::value::list([key.into()]));
        project.put("platforms", utopia_database::value::list([platform.into()]));
        project.put("status", "paused".into());
        let p = Project::from(&project);
        assert_eq!(p.sequence, "42");
        assert_eq!(p.keys[0].sequence, "7");
        assert!(p.keys[0].with_new_sdk("php").is_none());
        assert_eq!(
            p.keys[0].with_new_sdk("rust"),
            Some(utopia_database::value::list(sdks.into_iter().chain(["rust".into()])))
        );
        assert_eq!(p.keys[0].scopes, vec!["users.read"]);
        assert_eq!(p.platforms[0].kind, "flutter-ios");
        assert_eq!(p.created_at, Timestamp::parse("2025-03-04 10:11:12.345"));
        assert_eq!(p.read_roles(), vec!["team:t"]);
        assert_eq!(p.auths, Value::Array(Vec::new()));
        assert_eq!(p.document.get("status"), Some(&"paused".into()));
        assert!(Project::empty().document.is_empty());
    }
}
