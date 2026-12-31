//! Appwrite's databases on `utopia-database`.
//!
//! * [`Databases`]: the platform database and per-project databases
//!   (dedicated namespaces or shared tables), configured as
//!   `Appwrite\Database\Factory` configures them.
//! * [`filters`]: the attribute filters of `app/init/database/filters.php`.
//! * [`documents`]: typed views of the documents the Rust services read.
//! * [`collections`]: the `Queries\*` validators of list endpoints.

pub mod collections;
pub mod cursor;
pub mod documents;
pub mod filters;
pub mod formats;
pub mod list_cache;
mod loads;
pub mod memberships;
pub mod placement;
pub mod project;
pub mod project_keys;
pub mod targets;
pub mod users;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use utopia_cache::Cache;
use utopia_database::adapter::overlay::{Buffer, Overlay};
use utopia_database::adapter::pool::{Lane, Pool, Pooled};
use utopia_database::adapter::sql::Engine;
use utopia_database::database::Hook;
use utopia_database::event::Event;
use utopia_database::hook::relationships::Relationships;
use utopia_database::hook::{Permissions, Tenancy};
use utopia_database::value::to_text;
use utopia_database::{Adapter, Authorization, Database, Document, Value};

use crate::shadow::{Shadow, WriteGuard};
use crate::{Error, ErrorType, Result};

pub use project::Project;

/// `APP_DATABASE`: the schema every table lives in.
pub const SCHEMA: &str = "appwrite";

/// `APP_DATABASE_QUERY_MAX_VALUES`.
pub const QUERY_MAX_VALUES: i64 = 500;

/// `Factory::CONSOLE_PROJECT`: the console project's internal id.
const CONSOLE_PROJECT: &str = "console";

/// `APP_LIMIT_COUNT`.
pub const LIMIT_COUNT: i64 = 5000;

utopia_async::task_local! {
    static REPORTED: ();
}

/// Runs `write`, whose purges an edition's hooks return the result of ([`is_reported`]).
pub async fn reported<F: Future>(write: F) -> F::Output {
    REPORTED.scope((), write).await
}

/// Whether the write under way asked for the result of its purges ([`reported`]).
pub fn is_reported() -> bool {
    REPORTED.try_with(|()| ()).is_ok()
}

/// `ID::unique()`. In a dry run ([`crate::shadow::DryRun`]), the ids PHP generated first.
pub fn unique_id() -> String {
    utopia_database::id::unique().unwrap_or_default()
}

/// `Appwrite\Utopia\Database\Hook\UniqueId`: a nested related document a write creates
/// without an ID, or with the `unique()` placeholder clients send, gets a generated one
/// ([`unique_id`]).
pub struct UniqueId;

#[async_trait::async_trait]
impl utopia_database::hook::Nested for UniqueId {
    async fn prepare(
        &self,
        _collection: &utopia_database::Collection,
        mut document: utopia_database::Document,
    ) -> utopia_database::Result<utopia_database::Document> {
        if matches!(document.id(), "" | "unique()") {
            document.put("$id", Value::from(unique_id().as_str()));
        }
        Ok(document)
    }
}

/// The connections of one database server, as PHP's `pools` group holds
/// them. Idle connections wait in a [`utopia_pools::Channel`], as in PHP's
/// Swoole pool adapter: a request finding none waits for one to come back
/// instead of polling for it.
#[derive(Clone)]
pub struct Connections {
    pub pool: utopia_pools::Pool<Pooled, utopia_pools::Channel<Pooled>>,
}

impl Connections {
    /// A database adapter drawing connections from this pool, under
    /// `hostname`: the hostname is part of the cache keys. With `lane`, its long reads hold
    /// the lane's share of the pool at most ([`Lane`]).
    fn adapter(&self, hostname: &str, lane: Option<&Lane>) -> Arc<dyn Adapter> {
        let adapter = Pool::new(self.pool.clone());
        let adapter = match lane {
            Some(lane) => adapter.with_lane(lane.clone()),
            None => adapter,
        };
        adapter.set_hostname(hostname);
        Arc::new(adapter)
    }
}

/// A pool of a product that keeps its collections apart from the projects' own (`documentsdb_*`,
/// `vectorsdb_*`). Its server is reached on first use: an install without the product has none.
pub(crate) struct Product {
    pub connections: Connections,
    /// The database of a MongoDB pool; `None` for the one every other pool uses.
    pub schema: Option<String>,
    pub shared_tables: bool,
    pub schemaless: bool,
    /// Whether the pool has answered what a handle asks without waiting ([`Pool::warm`]).
    pub warm: AtomicBool,
}

type ProjectHandle = Box<dyn Fn(&Project, &Database) -> Result<()> + Send + Sync>;

/// The host of a database's `dsn`, or of its `project`'s without one. Only the host: a DSN may
/// carry credentials.
pub fn server(dsn: &str, project: &str) -> String {
    let dsn = if dsn.is_empty() { project } else { dsn };
    let parsed = utopia_dsn::Dsn::parse(dsn).or_else(|_| utopia_dsn::Dsn::parse(&format!("mysql://{dsn}")));
    parsed.map(|dsn| dsn.host().to_owned()).unwrap_or_default()
}

/// Platform (`_console`) and project databases (`Appwrite\Database\Factory`).
pub struct Databases {
    pools: HashMap<String, Connections>,
    cache: Arc<Cache>,
    /// Same backend and namespace, with a refill grace window for dedicated compute only. Set once at
    /// startup, after the state shares its databases with the `encrypt` filter.
    pub(crate) dedicated_cache: OnceLock<Arc<Cache>>,
    /// The products' pools, by name. Set once at startup.
    pub(crate) products: OnceLock<HashMap<String, Product>>,
    /// The platform database's namespace (`Factory`'s `$platformNamespace`).
    platform_namespace: String,
    /// Where the image installs server-ce's `filters.php` ([`filters::register`]).
    filters_path: String,
    shared_tables: Vec<String>,
    /// `APP_DATABASE_TIMEOUT_MILLISECONDS_API`.
    timeout: i64,
    /// `gethostname()`, the `host` of every database's metadata.
    hostname: String,
    /// Shadow mode: every database refuses writes.
    guard: Option<Arc<WriteGuard>>,
    /// Shadow mode: the lane of each pool, by name ([`crate::shadow::lane`]).
    lanes: HashMap<String, Lane>,
    /// The hostname of a pool's adapter, where it is not the pool's name
    /// ([`Databases::with_hostnames`]).
    hostnames: HashMap<String, String>,
    /// The engine of a pool, where the process knows it ([`Databases::with_engines`]).
    engines: HashMap<String, Engine>,
    /// The edition's hooks on every platform database ([`Databases::with_platform_hooks`]).
    platform_hooks: Vec<Hook>,
    /// The edition's hooks on every project database ([`Databases::with_project_hooks`]).
    project_hooks: Vec<Hook>,
    project_handle: Option<ProjectHandle>,
    /// The edition's hooks on the databases of one tenant, by tenant
    /// ([`Databases::with_tenant_hooks`]).
    tenant_hooks: HashMap<i64, Vec<Hook>>,
    /// The platform database's cache writer timeout, where the edition sets one
    /// ([`Databases::with_platform_cache_writer_timeout`]).
    platform_cache_writer_timeout: Option<i64>,
}

impl Databases {
    /// `pools` by name (`console`, `database_<name>`), the platform database
    /// under `platform_namespace` (`_console`); registers Appwrite's filters
    /// with the signatures of the `filters.php` at `filters_path`
    /// ([`filters::FILTERS_PHP`] in CE's image), and its attribute formats ([`formats`]).
    pub fn new(
        pools: HashMap<String, Connections>,
        cache: Arc<Cache>,
        platform_namespace: &str,
        filters_path: &str,
        shared_tables: Vec<String>,
        timeout: std::time::Duration,
    ) -> Self {
        filters::register(filters_path);
        formats::register();
        Self {
            pools,
            cache,
            dedicated_cache: OnceLock::new(),
            products: OnceLock::new(),
            platform_namespace: platform_namespace.to_owned(),
            filters_path: filters_path.to_owned(),
            shared_tables,
            timeout: timeout.as_millis() as i64,
            hostname: php_std::system::gethostname(),
            guard: None,
            lanes: HashMap::new(),
            hostnames: HashMap::new(),
            engines: HashMap::new(),
            platform_hooks: Vec::new(),
            project_hooks: Vec::new(),
            project_handle: None,
            tenant_hooks: HashMap::new(),
            platform_cache_writer_timeout: None,
        }
    }

    /// Databases whose adapters report `hostnames` (by pool) instead of
    /// their pool's name. CE's factory names each adapter after its pool
    /// (`(new DatabasePool($pools->get($name)))->setHostname($name)`). A
    /// factory that names none, as Cloud's does, leaves PHP reporting the
    /// host of the connection's DSN, and the cache keys carry it.
    pub fn with_hostnames(mut self, hostnames: HashMap<String, String>) -> Self {
        self.hostnames = hostnames;
        self
    }

    /// Names the engine of each pool. A replay ([`crate::shadow::Mode::Replay`]) carries rows
    /// as PHP's MariaDB adapter stores them, which is how MariaDB and MySQL give them and not
    /// how Postgres does: one for a project on a pool of another engine, or of none named
    /// here, is refused. SQLite is no server's engine: it is served so that the tests, whose
    /// pools are SQLite, replay the rows MariaDB gave.
    pub fn with_engines(mut self, engines: HashMap<String, Engine>) -> Self {
        self.engines = engines;
        self
    }

    /// Databases whose every platform database has `hooks` after its own: the hooks an edition
    /// adds to `dbForPlatform` (Cloud's cross-region cache purge, for one).
    pub fn with_platform_hooks(mut self, hooks: Vec<Hook>) -> Self {
        self.platform_hooks = hooks;
        self
    }

    /// Databases whose every platform database treats a cache writer that has not finished
    /// after `seconds` as abandoned (`setCacheWriterTimeout()` in an edition's
    /// `Factory::platform()`). Without it the platform database keeps the library's default,
    /// [`utopia_database::cache::Scope::WRITER_TIMEOUT`], as CE's PHP does.
    pub fn with_platform_cache_writer_timeout(mut self, seconds: Option<i64>) -> Self {
        self.platform_cache_writer_timeout = seconds;
        self
    }

    /// Databases whose every project database has `hooks` after its own: the hooks an edition
    /// adds to `dbForProject` and to each database a project keeps its collections in (Cloud's
    /// per-tenant query rewrites, for one). The console project's database is the platform's,
    /// which has the platform hooks instead.
    pub fn with_project_hooks(mut self, hooks: Vec<Hook>) -> Self {
        self.project_hooks = hooks;
        self
    }

    pub(crate) fn with_project_handle(mut self, hook: ProjectHandle) -> Self {
        self.project_handle = Some(hook);
        self
    }

    /// Databases whose project databases on shared tables also have `hooks[tenant]` when their
    /// tenant (the project's sequence) is `tenant`, after the project hooks: an edition's
    /// rewrites of one tenant's reads, as Cloud's `Database::applyOverrides()` makes them when
    /// `getTenant()` is that tenant. A database without a tenant (a project on tables of its
    /// own, a dedicated database) gets none, as `getTenant()` is null there.
    pub fn with_tenant_hooks(mut self, hooks: HashMap<i64, Vec<Hook>>) -> Self {
        self.tenant_hooks = hooks;
        self
    }

    /// The databases of a shadow process: each refuses every write
    /// ([`WriteGuard`]), no statement runs past [`crate::shadow::statement_timeout`], and the
    /// long reads of each pool hold its lane's share of it at most ([`crate::shadow::lane`]).
    pub fn with_shadow(mut self, shadow: Option<Arc<Shadow>>) -> Self {
        if let Some(shadow) = &shadow {
            self.timeout = shadow_timeout(self.timeout, crate::shadow::statement_timeout());
            self.lanes = self
                .pools
                .iter()
                .map(|(name, connections)| {
                    (name.clone(), crate::shadow::lane(shadow.clone(), name, connections.pool.size()))
                })
                .collect();
        }
        self.guard = shadow.map(|shadow| Arc::new(WriteGuard::new(shadow)));
        self
    }

    /// A database on pool `name`, with the settings every Appwrite database
    /// has (`Factory::platform()` / `project()` before their scoping):
    /// `newDatabase()`, `setDatabase()`, `setAuthorization()`,
    /// `setDropUnknownAttributes(true)`, `configureDocumentTypes()` and
    /// `configureOptions()`.
    ///
    /// With `buffer` the database is a dry run: an [`Overlay`] over the pool's adapter, which
    /// shares that adapter's settings, so the shadow guards [`Databases::hooks`] adds stay on
    /// the adapter under it.
    fn database(
        &self,
        name: &str,
        authorization: Arc<Authorization>,
        project: &str,
        buffer: Option<Arc<Buffer>>,
    ) -> Result<Database> {
        let connections =
            self.pools.get(name).ok_or_else(|| Error::internal(format!("Unknown database pool: {name}")))?;
        let hostname = self.hostnames.get(name).map_or(name, String::as_str);
        let adapter = connections.adapter(hostname, self.lanes.get(name));
        let database = self.database_on(adapter, authorization, project, buffer)?;
        database.set_database(SCHEMA);
        // One request holds at most half the pool, its own connection included.
        database.set_fan_out((connections.pool.size() / 2).saturating_sub(1));
        Ok(database)
    }

    /// [`Databases::database`] on `adapter`, without its schema.
    fn database_on(
        &self,
        adapter: Arc<dyn Adapter>,
        authorization: Arc<Authorization>,
        project: &str,
        buffer: Option<Arc<Buffer>>,
    ) -> Result<Database> {
        let adapter: Arc<dyn Adapter> = match buffer {
            Some(buffer) => Arc::new(Overlay::new(adapter, buffer)),
            None => adapter,
        };
        let database = Database::new(adapter, self.cache.clone());
        database.set_authorization(authorization);
        database.set_drop_unknown_attributes(true);
        database.set_document_type("users", "Appwrite\\Utopia\\Database\\Documents\\User");
        database.set_metadata("host", Value::from(self.hostname.as_str()));
        database.set_metadata("project", Value::from(project));
        if self.timeout > 0 {
            database.set_timeout(self.timeout, Event::All)?;
        }
        database.set_max_query_values(QUERY_MAX_VALUES);
        Ok(database)
    }

    /// `applyHooks()` (without relationships): permissions, and the tenant
    /// of rows under shared tables. In shadow mode, the write guard.
    fn hooks(&self, database: Database) -> Result<Database> {
        if let Some(guard) = &self.guard {
            // The adapter refuses whatever is not a read, raw statements
            // included; every refusal is counted and logged.
            database.set_read_only(Some(guard.refused()));
            database.add_hook(Hook::transform(guard.clone()))?;
            database.add_hook(Hook::write(guard.clone()))?;
        }
        database.add_hook(Hook::write(Arc::new(Permissions::new())))?;
        if database.shared_tables() && !matches!(database.tenant(), Value::Null) {
            database.add_hook(Hook::write(Arc::new(Tenancy::default())))?;
        }
        Ok(database)
    }

    /// `database` with the edition's project hooks ([`Databases::with_project_hooks`]), then
    /// the hooks of its tenant ([`Databases::with_tenant_hooks`]).
    fn project_hooks(&self, database: Database) -> Result<Database> {
        for hook in &self.project_hooks {
            database.add_hook(hook.clone())?;
        }
        if !self.tenant_hooks.is_empty()
            && database.shared_tables()
            && let Value::Int(tenant) = database.tenant()
        {
            for hook in self.tenant_hooks.get(&tenant).into_iter().flatten() {
                database.add_hook(hook.clone())?;
            }
        }
        Ok(database)
    }

    /// The `scope` of `database`'s metadata, next to its `host` and `project`: what its
    /// statements are run for, written into their comments (`api.<METHOD>.<path>` for a request).
    pub fn scope(database: &Database, scope: &str) {
        database.set_metadata("scope", Value::from(scope));
    }

    /// An authorization that checks nothing, for work done outside a
    /// request's permissions (PHP wraps it in `$authorization->skip()`).
    pub fn unchecked() -> Arc<Authorization> {
        Arc::new(Authorization::new(false))
    }

    /// `dbForPlatform`.
    pub fn platform(&self, authorization: Arc<Authorization>) -> Result<Database> {
        let database = self.database("console", authorization, Project::CONSOLE, None)?;
        database.set_namespace(&self.platform_namespace);
        if let Some(seconds) = self.platform_cache_writer_timeout {
            database.set_cache_writer_timeout(seconds);
        }
        let database = self.hooks(database)?;
        for hook in &self.platform_hooks {
            database.add_hook(hook.clone())?;
        }
        Ok(database)
    }

    /// The platform database when it serves as the request's project database.
    pub(crate) fn platform_for_project(&self, authorization: Arc<Authorization>) -> Result<Database> {
        // A dry run can buffer only project writes. Keep the platform read-only.
        if self.guard.is_some()
            && let Some(run) = crate::shadow::dry_run()
        {
            run.skipped("console-project");
            return Err(Error::with_message(
                ErrorType::GeneralNotImplemented,
                "A dry run does not cover the console project.",
            ));
        }
        self.platform(authorization)
    }

    /// `dbForProject` (`getProjectDB`): the platform database for the
    /// console project.
    pub fn project(&self, project: &Project, authorization: Arc<Authorization>) -> Result<Database> {
        if project.is_console() || project.id.is_empty() {
            return self.platform_for_project(authorization);
        }
        if project.database.is_empty() {
            return Err(Error::with_message(ErrorType::GeneralServerError, "Project database is not configured"));
        }
        // A bare pool name (no scheme) reads as `mysql://<name>`, as in PHP.
        let dsn = utopia_dsn::Dsn::parse(&project.database)
            .or_else(|_| utopia_dsn::Dsn::parse(&format!("mysql://{}", project.database)))
            .map_err(|e| Error::internal(format!("Invalid project database DSN: {e}")))?;
        // A shadow process's dry run of a write: the project's documents are read through its
        // overlay and written to its buffer. The platform database is not part of it.
        let run = self.guard.as_ref().and_then(|_| crate::shadow::dry_run());
        if let Some(run) = &run
            && run.mode() == crate::shadow::Mode::Replay
            && !matches!(self.engines.get(dsn.host()), Some(Engine::MariaDb | Engine::MySql | Engine::Sqlite))
        {
            run.skipped("engine");
            return Err(Error::with_code(
                ErrorType::GeneralNotImplemented,
                "A replay is served for a project on MariaDB or MySQL only.",
                409,
            ));
        }
        let buffer = run.map(|run| run.buffer());
        let database = self.database(dsn.host(), authorization, &project.id, buffer)?;
        if self.shared_tables.iter().any(|t| t == dsn.host()) {
            let namespace = match dsn.param("namespace") {
                Ok(Some(ns)) => String::from_utf8_lossy(ns).into_owned(),
                _ => String::new(),
            };
            database
                .set_shared_tables(true)
                .set_global_collections(&collections::project_global_collections())
                .set_tenant(project.tenant());
            database.set_namespace(&namespace);
        } else {
            database.set_shared_tables(false).set_tenant(Value::Null);
            database.set_namespace(&format!("_{}", project.sequence));
        }
        record_key_version(project, &database);
        let database = self.project_hooks(self.hooks(database)?)?;
        if let Some(opened) = &self.project_handle {
            opened(project, &database)?;
        }
        Ok(database)
    }

    /// `getDatabasesDB($database)` (`Factory::tenant()`): the database a database of the
    /// project keeps its collections in, `dsn` being its `database` attribute. It is configured
    /// as `tenant()` configures it: no unknown attributes dropped, grants checked, and the
    /// relationships hook, then [`UniqueId`], which acts on writes only.
    ///
    /// `None` when the database is not on the project's database server (a dedicated
    /// database, which an edition opens with [`Databases::dedicated`]), and for the console
    /// project.
    pub fn tenant(&self, dsn: &str, project: &Project, authorization: Arc<Authorization>) -> Result<Option<Database>> {
        if project.is_console() || project.id.is_empty() || project.database.is_empty() {
            return Ok(None);
        }
        let parse = |value: &str| {
            utopia_dsn::Dsn::parse(value)
                .or_else(|_| utopia_dsn::Dsn::parse(&format!("mysql://{value}")))
                .map_err(|e| Error::internal(format!("Invalid database DSN: {e}")))
        };
        let project_dsn = parse(&project.database)?;
        let database_dsn = if dsn.is_empty() { project_dsn.clone() } else { parse(dsn)? };
        if database_dsn.host() != project_dsn.host() {
            return Ok(None);
        }
        let database = self.project(project, authorization)?;
        database.set_drop_unknown_attributes(false);
        database.set_check_grants(true);
        database.add_hook(Hook::Relationships(Arc::new(Relationships::default())))?;
        database.add_hook(Hook::nested(Arc::new(UniqueId)))?;
        Ok(Some(database))
    }

    /// [`Databases::tenant`] for a database on a product's own server; `None` when `dsn` names none.
    pub(crate) async fn product(
        &self,
        dsn: &str,
        project: &Project,
        authorization: Arc<Authorization>,
    ) -> Result<Option<Database>> {
        if project.is_console() || project.id.is_empty() {
            return Ok(None);
        }
        let Ok(dsn) = utopia_dsn::Dsn::parse(dsn).or_else(|_| utopia_dsn::Dsn::parse(&format!("mysql://{dsn}"))) else {
            return Ok(None);
        };
        let Some(product) = self.products.get().and_then(|products| products.get(dsn.host())) else {
            return Ok(None);
        };
        if let Some(run) = self.guard.as_ref().and_then(|_| crate::shadow::dry_run()) {
            run.skipped("engine");
            return Err(Error::with_code(
                ErrorType::GeneralNotImplemented,
                "A dry run is served for the project's own database only.",
                409,
            ));
        }
        if !product.warm.load(Ordering::Acquire) {
            Pool::new(product.connections.pool.clone()).warm().await?;
            product.warm.store(true, Ordering::Release);
        }
        let adapter = product.connections.adapter(dsn.host(), None);
        let database = self.database_on(adapter, authorization, &project.id, None)?;
        database.set_database(product.schema.as_deref().unwrap_or(SCHEMA));
        database.set_fan_out((product.connections.pool.size() / 2).saturating_sub(1));
        if database.adapter().schemaless().is_some() {
            database.set_schemaless(product.schemaless)?;
        }
        if product.shared_tables {
            let namespace = match dsn.param("namespace") {
                Ok(Some(namespace)) => String::from_utf8_lossy(namespace).into_owned(),
                _ => String::new(),
            };
            database
                .set_shared_tables(true)
                .set_global_collections(&collections::project_global_collections())
                .set_tenant(project.tenant());
            database.set_namespace(&namespace);
        } else {
            database.set_shared_tables(false).set_tenant(Value::Null);
            database.set_namespace(&format!("_{}", project.sequence));
        }
        record_key_version(project, &database);
        let database = self.project_hooks(self.hooks(database)?)?;
        database.set_drop_unknown_attributes(false);
        database.set_check_grants(true);
        database.add_hook(Hook::Relationships(Arc::new(Relationships::default())))?;
        database.add_hook(Hook::nested(Arc::new(UniqueId)))?;
        Ok(Some(database))
    }

    /// `Factory::tenant()` for a dedicated database: the database a database of the project
    /// keeps its collections in when an edition keeps it on a server of its own, `adapter`
    /// being a connection to that server the edition opened, in its `schema`. It is configured
    /// as [`Databases::tenant`] configures one, except that its tables carry no namespace, its
    /// rows no tenant, and its documents are cached under `cache_name`
    /// (`setSharedTables(false)->setTenant(null)->setNamespace('')->setCacheName(...)`). In a
    /// shadow process it refuses writes, and a dry run reads through it, a replay only on
    /// MariaDB or MySQL (`engine`), as [`Databases::project`] does. A read that loses its
    /// connection runs again once on another (`DedicatedPool`'s replay of a read), since a
    /// dedicated server is reached through a proxy that may close a connection it saw idle.
    pub fn dedicated(
        &self,
        adapter: Arc<dyn Adapter>,
        engine: impl Into<Option<Engine>>,
        schema: &str,
        cache_name: &str,
        project: &Project,
        authorization: Arc<Authorization>,
    ) -> Result<Database> {
        let engine = engine.into();
        let run = self.guard.as_ref().and_then(|_| crate::shadow::dry_run());
        if let Some(run) = &run
            && run.mode() == crate::shadow::Mode::Replay
            && !matches!(engine, Some(Engine::MariaDb | Engine::MySql | Engine::Sqlite))
        {
            run.skipped("engine");
            return Err(Error::with_code(
                ErrorType::GeneralNotImplemented,
                "A replay is served for a project on MariaDB or MySQL only.",
                409,
            ));
        }
        let buffer = run.map(|run| run.buffer());
        let database = self.database_on(adapter, authorization, &project.id, buffer)?;
        database.set_database(schema);
        database.set_shared_tables(false).set_tenant(Value::Null);
        database.set_namespace("");
        database.set_cache_name(cache_name);
        if self.guard.is_none()
            && let Some(cache) = self.dedicated_cache.get()
        {
            database.set_cache(cache.clone());
        }
        database.set_replay_reads(true);
        record_key_version(project, &database);
        let database = self.project_hooks(self.hooks(database)?)?;
        database.set_drop_unknown_attributes(false);
        database.set_check_grants(true);
        database.add_hook(Hook::Relationships(Arc::new(Relationships::default())))?;
        database.add_hook(Hook::nested(Arc::new(UniqueId)))?;
        Ok(database)
    }

    /// The path the filters' signatures carry ([`filters::register`]).
    pub fn filters_path(&self) -> &str {
        &self.filters_path
    }

    pub fn cache(&self) -> &Arc<Cache> {
        &self.cache
    }

    /// Ping every configured alias, reporting failed pools together without driver details.
    pub(crate) async fn health(&self, names: Vec<String>) -> Result<Vec<(String, u64)>> {
        use utopia_database::adapter::Connection;

        let mut statuses = Vec::with_capacity(names.len());
        let mut failures = Vec::new();
        for name in names {
            let Some(connections) = self.pools.get(&name) else {
                failures.push(name);
                continue;
            };
            let pool = Pool::new(connections.pool.clone());
            let start = std::time::Instant::now();
            if matches!(pool.ping().await, Ok(true)) {
                let ping = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;
                statuses.push((name, ping));
            } else {
                failures.push(name);
            }
        }
        if !failures.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralServerError,
                format!("DB failure on: {}", failures.join(", ")),
            ));
        }
        Ok(statuses)
    }

    pub fn pools(&self) -> impl Iterator<Item = (&String, &Connections)> {
        self.pools.iter()
    }
}

/// A shadow process's statement timeout in milliseconds: `configured`, at most `cap`. None
/// (0) stays none: an engine without statement timeouts (SQLite) is configured without one.
fn shadow_timeout(configured: i64, cap: std::time::Duration) -> i64 {
    let cap = i64::try_from(cap.as_millis()).unwrap_or(i64::MAX).max(1);
    if configured > 0 { configured.min(cap) } else { 0 }
}

/// `Owner::getProject()`: the internal id of the project owning a row of `collection` read through
/// `database`, told only by where the row lives; empty where PHP throws because it cannot be told.
/// `platform` is whether `database` is the platform database ([`is_platform`]). Fails only when a
/// schedule's project, named by its ID, cannot be read.
pub(crate) async fn get_project(
    database: &Database,
    platform: bool,
    collection: &str,
    document: &Document,
) -> std::result::Result<String, String> {
    if database.shared_tables() {
        let tenant = if database.tenant_per_document() { document.tenant() } else { Some(database.tenant()) };
        return Ok(tenant.map(|tenant| to_text(&tenant)).unwrap_or_default());
    }
    let namespace = database.namespace();
    if platform {
        let text = |key: &str| document.get(key).map(to_text).unwrap_or_default();
        let project = get_platform_project(collection, document);
        // Backup schedules, and older schedules, name their project only by its ID
        if collection == "schedules"
            && project.is_empty()
            && matches!(text("resourceType").as_str(), "backup" | "function" | "execution" | "message")
        {
            return get_project_sequence(database, &text("projectId")).await;
        }
        return Ok(project);
    }
    // A project with tables of its own is in namespace `_<project internal id>`.
    Ok(namespace.strip_prefix('_').map(str::to_owned).unwrap_or_default())
}

/// `Owner::getProjectSequence()`: the internal id of the project `project_id`, read on the platform
/// handle `platform` as PHP reads it (authorization skipped, through the document cache); empty
/// when it names none or the project does not exist.
async fn get_project_sequence(platform: &Database, project_id: &str) -> std::result::Result<String, String> {
    if project_id.is_empty() {
        return Ok(String::new());
    }
    let project = platform
        .authorization()
        .skip(platform.get_document("projects", project_id, Vec::new(), false))
        .await
        .map_err(|e| format!("Project {project_id} is not readable: {e}"))?;
    Ok(project.sequence().map(to_text).unwrap_or_default())
}

/// `Owner::isPlatform()`: whether `database` is the platform database `platform`. No shared
/// tables, the platform's namespace, and the same adapter or pool; only adapters of their own,
/// which hold their connection, are told apart by hostname.
pub(crate) async fn is_platform(database: &Database, platform: &Database) -> bool {
    if database.shared_tables() || database.namespace() != platform.namespace() {
        return false;
    }
    if Arc::ptr_eq(database.adapter(), platform.adapter()) {
        return true;
    }
    if let (Some(pool), Some(platform)) = (database.adapter().pool_name(), platform.adapter().pool_name()) {
        return pool == platform;
    }
    matches!((database.hostname().await, platform.hostname().await), (Ok(a), Ok(b)) if a == b)
}

/// `Owner::isProjectRow()`: whether a row of `collection` is a project's own `projects` row, of any
/// project or only of `project`, an internal id.
pub(crate) fn is_project_row(collection: &str, document: &Document, project: Option<&str>) -> bool {
    collection == "projects"
        && project.is_none_or(|project| document.sequence().map(to_text).as_deref() == Some(project))
}

/// `Owner::isUnkeyedProjectRow()`: whether a row being written is a project's own `projects` row
/// before it has a key, with no internal id yet or at version 0. The document of a bulk update is no
/// row: it stands for every row it matches, which may have keys, and has no `$id`.
pub(crate) fn is_unkeyed_project_row(collection: &str, document: &Document) -> bool {
    is_project_row(collection, document, None)
        && !document.id().is_empty()
        && (document.sequence().is_none_or(|sequence| to_text(sequence).is_empty())
            || project_keys::version(document) == 0)
}

/// `Owner::getPlatformProject()`: the project a row of a platform collection belongs to.
fn get_platform_project(collection: &str, document: &Document) -> String {
    let text = |key: &str| document.get(key).map(to_text).unwrap_or_default();
    match collection {
        // The console's own users, and what signs them in.
        "users" | "tokens" | "authenticators" | "challenges" | "sessions" | "devices" | "identities"
        | "memberships" | "providers" => CONSOLE_PROJECT.to_owned(),
        // Cloud's console collections, which CE's schema does not have
        "ssoProviders" | "appKeys" | "paymentMethods" | "billingInvoices_v2" => CONSOLE_PROJECT.to_owned(),
        "projects" => document.sequence().map(to_text).unwrap_or_default(),
        "schedules" => match text("resourceType").as_str() {
            "function" | "execution" | "message" => text("projectInternalId"),
            // An organization's monitor may have no project: its schedules are the console's
            "monitor" | "escalation" => Some(text("projectInternalId"))
                .filter(|project| !project.is_empty())
                .unwrap_or_else(|| CONSOLE_PROJECT.to_owned()),
            // [`get_project`] looks up a backup schedule's; unknown types have none
            _ => String::new(),
        },
        "webhooks" | "installations" => text("projectInternalId"),
        // A project's key belongs to it; organization and account keys to the console.
        "keys" => match text("resourceType").as_str() {
            "projects" => text("resourceInternalId"),
            "teams" | "users" => CONSOLE_PROJECT.to_owned(),
            _ => String::new(),
        },
        // Only a project's transfers are stored here.
        "transfers" if text("resourceType") == "projects" => text("resourceInternalId"),
        _ => String::new(),
    }
}

/// `Project\Keys::record()`: records on `database`, one of `project` or the platform's, the key version
/// the request read the project with. The `encrypt` filter writes the project's values with it, without
/// a `projects` read per value (`project_keys::recorded`).
pub(crate) fn record_key_version(project: &Project, database: &Database) {
    if let Some(Value::Int(version)) = project.document.get("encryptionKeyVersion")
        && project_keys::recorded(database, &project.sequence) != u64::try_from(*version).ok()
    {
        // No version while the project changes: a write in between looks its own up.
        database.set_metadata(project_keys::VERSION, Value::Int(0));
        database.set_metadata(project_keys::SEQUENCE, Value::from(project.sequence.as_str()));
        database.set_metadata(project_keys::VERSION, Value::Int(*version));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_projects_databases_record_its_key_version() {
        filters::tests::serial(async {
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let databases = databases_with(cache, "_console", std::time::Duration::ZERO).await;
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();
            let recorded = |db: &Database| {
                let metadata = db.metadata();
                [project_keys::SEQUENCE, project_keys::VERSION]
                    .map(|key| metadata.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
            };
            let db = databases.project(&project, Databases::unchecked()).unwrap();
            assert_eq!(recorded(&db), [None, None], "a project read without the attribute records nothing");

            project.document.put("encryptionKeyVersion", Value::Int(1));
            let db = databases.project(&project, Databases::unchecked()).unwrap();
            assert_eq!(recorded(&db), [Some(Value::from("7")), Some(Value::Int(1))]);
            let db = databases.tenant("", &project, Databases::unchecked()).unwrap().unwrap();
            assert_eq!(recorded(&db), [Some(Value::from("7")), Some(Value::Int(1))]);

            let product = Product {
                connections: sqlite_pool("documentsdb").await,
                schema: None,
                shared_tables: false,
                schemaless: false,
                warm: AtomicBool::new(false),
            };
            assert!(databases.products.set(HashMap::from([("documentsdb".to_owned(), product)])).is_ok());
            let db = databases.product("documentsdb", &project, Databases::unchecked()).await.unwrap().unwrap();
            assert_eq!(recorded(&db), [Some(Value::from("7")), Some(Value::Int(1))]);

            // A platform database records nothing by itself, then the project the request acts in. Another
            // project replaces both, and one without a version leaves both to the project before it.
            let db = databases.platform(Databases::unchecked()).unwrap();
            assert_eq!(recorded(&db), [None, None]);
            record_key_version(&project, &db);
            assert_eq!(recorded(&db), [Some(Value::from("7")), Some(Value::Int(1))]);
            project.sequence = "8".to_owned();
            project.document.put("encryptionKeyVersion", Value::Int(0));
            record_key_version(&project, &db);
            assert_eq!(recorded(&db), [Some(Value::from("8")), Some(Value::Int(0))]);
            record_key_version(&Project::empty(), &db);
            assert_eq!(recorded(&db), [Some(Value::from("8")), Some(Value::Int(0))]);
        });
    }

    #[test]
    fn organization_and_account_keys_belong_to_the_console() {
        let key = |kind: &str| {
            let mut document = Document::default();
            document.put("resourceType", Value::from(kind));
            document.put("resourceInternalId", Value::from("42"));
            document
        };
        assert_eq!(get_platform_project("keys", &key("projects")), "42");
        assert_eq!(get_platform_project("keys", &key("teams")), CONSOLE_PROJECT);
        assert_eq!(get_platform_project("keys", &key("users")), CONSOLE_PROJECT);
        assert_eq!(get_platform_project("keys", &key("other")), "");
        // Only a project's transfers are stored on the platform.
        assert_eq!(get_platform_project("transfers", &key("projects")), "42");
        assert_eq!(get_platform_project("transfers", &key("teams")), "");
    }

    /// The platform rows PHP's `OwnerTest` runs too (`tests/resources/encryption/platform-owners.json`):
    /// the same owner, or none, which [`project_keys::decrypt`] refuses as PHP does.
    #[test]
    fn platform_rows_belong_to_the_project_php_names() {
        filters::tests::serial(async {
            let fixture: serde_json::Value =
                serde_json::from_str(include_str!("../../../../../tests/resources/encryption/platform-owners.json"))
                    .unwrap();
            // No statement timeout: SQLite has none.
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let databases = databases_with(cache, "_console", std::time::Duration::ZERO).await;
            let platform = databases.platform(Databases::unchecked()).unwrap();
            platform.create(None).await.unwrap();
            let projects = utopia_database::Collection::create(
                "projects",
                "projects",
                Vec::new(),
                Vec::new(),
                None,
                false,
                utopia_database::Array::new(),
            )
            .unwrap();
            platform.create_collection(projects).await.unwrap();
            let document = |json: &serde_json::Value| {
                let mut document = Document::default();
                for (key, value) in json.as_object().unwrap() {
                    document.put(key.as_str(), value.as_str().map_or(Value::Null, Value::from));
                }
                document
            };
            for project in fixture["projects"].as_array().unwrap() {
                platform.authorization().skip(platform.create_document("projects", document(project))).await.unwrap();
            }

            for case in fixture["cases"].as_array().unwrap() {
                let name = case["name"].as_str().unwrap();
                let collection = case["collection"].as_str().unwrap();
                let owner = get_project(&platform, true, collection, &document(&case["document"])).await;
                assert_eq!(owner, Ok(case["owner"].as_str().unwrap_or_default().to_owned()), "{name}");
            }
        });
    }

    /// `Owner::isPlatform()`: a handle is the platform's when it is the same adapter, or both draw
    /// from the same pool. Pools are told apart by name, not by the host their connections name,
    /// which two pools on one database server share.
    #[test]
    fn the_platform_handle_is_told_by_its_pool_not_its_host() {
        filters::tests::serial(async {
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let handle = |adapter: Arc<dyn Adapter>| {
                let database = Database::new(adapter, cache.clone());
                database.set_database("appwrite");
                database.set_namespace("_console");
                database
            };
            let (console, main) = (sqlite_pool("console").await, sqlite_pool("database_db_main").await);
            let platform = handle(console.adapter("db.internal", None));

            // The same adapter, or another over the same pool, possibly behind a dry run's overlay.
            assert!(is_platform(&platform, &platform).await);
            assert!(is_platform(&handle(console.adapter("db.internal", None)), &platform).await);
            let overlay = Arc::new(Overlay::new(console.adapter("db.internal", None), Buffer::new()));
            assert!(is_platform(&handle(overlay), &platform).await);

            // Another pool on the same server, in the platform's namespace, is not the platform.
            assert!(!is_platform(&handle(main.adapter("db.internal", None)), &platform).await);
            let overlay = Arc::new(Overlay::new(main.adapter("db.internal", None), Buffer::new()));
            assert!(!is_platform(&handle(overlay), &platform).await);

            // Shared tables, or another namespace, never are.
            let shared = handle(console.adapter("db.internal", None));
            shared.set_shared_tables(true);
            assert!(!is_platform(&shared, &platform).await);
            let other = handle(console.adapter("db.internal", None));
            other.set_namespace("_42");
            assert!(!is_platform(&other, &platform).await);
        });
    }

    #[test]
    fn project_handle_runs_once_per_open_on_the_projects_server() {
        filters::tests::serial(async {
            use utopia_database::adapter::sql::Sql;
            let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let opened = calls.clone();
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let databases = databases_with(cache, "_console", std::time::Duration::ZERO).await.with_project_handle(
                Box::new(move |project, db| {
                    assert_eq!(project.id, "p1");
                    assert_eq!(db.namespace(), "_7");
                    opened.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    Ok(())
                }),
            );
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();
            let db = databases.project(&project, Databases::unchecked()).unwrap();
            let _copy = db.clone();
            assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 1);
            databases.tenant("", &project, Databases::unchecked()).unwrap().unwrap();
            assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 2);
            databases.project(&Project::empty(), Databases::unchecked()).unwrap();
            let adapter = Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory());
            databases
                .dedicated(
                    Arc::new(adapter.await.unwrap()),
                    Engine::Sqlite,
                    "default",
                    "dedicated",
                    &project,
                    Databases::unchecked(),
                )
                .unwrap();
            assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 2);
        });
    }

    /// Databases over pools of in-memory SQLite connections: the cache keys
    /// name the pool, which a database reads once it knows its adapter has
    /// a connection.
    async fn databases() -> Databases {
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
        databases_with(cache, "_console", std::time::Duration::from_secs(15)).await
    }

    /// [`databases`] over `cache`, the platform database under `platform_namespace`.
    async fn databases_with(cache: Arc<Cache>, platform_namespace: &str, timeout: std::time::Duration) -> Databases {
        let mut pools = HashMap::new();
        for name in ["console", "database_db_main"] {
            pools.insert(name.to_owned(), sqlite_pool(name).await);
        }
        Databases::new(pools, cache, platform_namespace, filters::FILTERS_PHP, Vec::new(), timeout)
    }

    /// A pool of one in-memory SQLite connection named `name`.
    async fn sqlite_pool(name: &str) -> Connections {
        use utopia_database::adapter::sql::{Engine, Sql};
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            name,
            1,
            || async {
                Ok::<_, utopia_database::Error>(Pooled::new(
                    Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory()).await?,
                ))
            },
            1.0,
        )
        .unwrap();
        Pool::new(pool.clone()).warm().await.unwrap();
        Connections { pool }
    }

    /// A shadow process's statements stop half a second after the API stops waiting for the
    /// copy (`_APP_RUST_SHADOW_TIMEOUT`, 2 seconds unless set): its databases' timeout is
    /// capped there. A live process keeps `APP_DATABASE_TIMEOUT_MILLISECONDS_API`.
    /// Serialized with the filters' registrations ([`filters::tests::serial`]).
    #[test]
    fn a_shadow_process_caps_each_statement_past_the_apis_wait() {
        use crate::shadow::Shadow;
        use utopia_database::event::Event;
        filters::tests::serial(async {
            let timeout = |databases: &Databases| {
                let database = databases.platform(Databases::unchecked()).unwrap();
                database.adapter().timeouts().unwrap().timeout(Event::All)
            };
            let live = databases().await.with_shadow(None);
            assert_eq!(timeout(&live), 15_000);
            let shadow = databases().await.with_shadow(Some(Arc::new(Shadow::default())));
            let cap = (crate::shadow::statement_timeout()).as_millis() as i64;
            assert_eq!(timeout(&shadow), cap);
            assert!(cap < 15_000);
        });
    }

    /// A shadow process's databases give every pool a lane of half its connections; a live
    /// process's give none.
    #[test]
    fn a_shadow_process_gives_each_pool_a_lane() {
        filters::tests::serial(async {
            let live = databases().await.with_shadow(None);
            assert!(live.lanes.is_empty());
            let shadow = databases().await.with_shadow(Some(Arc::new(Shadow::default())));
            let mut lanes: Vec<_> = shadow.lanes.iter().map(|(name, lane)| (name.as_str(), lane.size())).collect();
            lanes.sort();
            assert_eq!(lanes, [("console", 1), ("database_db_main", 1)]);
            // Reads still run through the lane: a free slot is taken and given back.
            let platform = shadow.platform(Databases::unchecked()).unwrap();
            platform.find("projects", vec![], utopia_database::PermissionType::Read).await.ok();
            assert!(shadow.lanes.values().all(|lane| lane.free() == lane.size()));
        });
    }

    #[test]
    fn a_shadow_timeout_is_the_configured_one_at_most_the_cap() {
        let cap = std::time::Duration::from_millis(2_500);
        assert_eq!(shadow_timeout(15_000, cap), 2_500);
        assert_eq!(shadow_timeout(1_000, cap), 1_000);
        assert_eq!(shadow_timeout(0, cap), 0, "an engine without timeouts gets none");
    }

    /// A replay's rows are as PHP's MariaDB adapter stores them, so a project on a pool of
    /// another engine, or of an engine nobody named, gets none: a 409 before any database is
    /// made, with nothing run. A dry run from the current state is served on any.
    /// Serialized with the filters' registrations ([`filters::tests::serial`]).
    #[test]
    fn a_replay_is_refused_for_a_project_on_another_engine() {
        filters::tests::serial(async {
            use crate::shadow::{DryRun, Shadow};
            let mut document = utopia_database::Document::default();
            document.put("$id", Value::from("p1"));
            document.put("$sequence", Value::from("1"));
            document.put("database", Value::from("database_db_main"));
            let project = Project::from(&document);
            let replay = || DryRun::replay(br#"{"state":{},"body":"{}"}"#, true).unwrap().0;
            let on = |engine: Option<Engine>| async move {
                let engines = engine.map(|engine| ("database_db_main".to_owned(), engine)).into_iter().collect();
                databases().await.with_engines(engines).with_shadow(Some(Arc::new(Shadow::default())))
            };

            for engine in [Some(Engine::Postgres), None] {
                let databases = on(engine).await;
                let run = replay();
                let refused =
                    run.scope(async { databases.project(&project, Arc::new(Authorization::new(true))) }).await;
                let Err(error) = refused else { panic!("a replay on {engine:?} was served") };
                assert_eq!(error.status(), 409, "{engine:?}");
                assert_eq!(error.kind.name(), "general_not_implemented", "{engine:?}");
                assert_eq!(run.effects()["skipped"], serde_json::json!(["engine"]), "{engine:?}");

                let current = DryRun::current(false);
                let served =
                    current.scope(async { databases.project(&project, Arc::new(Authorization::new(true))) }).await;
                assert!(served.is_ok(), "a dry run from the current state on {engine:?}");
            }
            for engine in [Some(Engine::MariaDb), Some(Engine::MySql), Some(Engine::Sqlite)] {
                let databases = on(engine).await;
                let served =
                    replay().scope(async { databases.project(&project, Arc::new(Authorization::new(true))) }).await;
                assert!(served.is_ok(), "{engine:?}");
            }
        });
    }

    /// Cloud's platform database (`platformNamespace: 'console15x'`) and its
    /// cache (`$cache->withNamespace('v2:')`): `withNamespace` puts the
    /// namespace before the database's key. Cloud's factory names no pooled
    /// adapter, so the key carries the host of the console's DSN and PHP stores
    /// `v2:default-cache-mariadb:appwrite:console15x::collection:projects:p1`.
    /// Serialized with the filters' registrations ([`filters::tests::serial`]).
    #[test]
    fn cloud_namespaces_match_php() {
        filters::tests::serial(async {
            let backing = Cache::from_dyn(Arc::new(utopia_cache::Memory::new()));
            let cache = Arc::new(backing.with_namespace("v2:"));
            let hostnames = HashMap::from([("console".to_owned(), "mariadb".to_owned())]);
            let databases = databases_with(cache.clone(), "console15x", std::time::Duration::from_secs(15))
                .await
                .with_hostnames(hostnames);
            let platform = databases.platform(Databases::unchecked()).unwrap();
            assert_eq!(platform.namespace(), "console15x");

            let (_, document, _) = platform.cache_keys("projects", Some("p1"), &[]).await.unwrap();
            assert_eq!(document, "default-cache-mariadb:appwrite:console15x::collection:projects:p1");
            // What PHP's `Cache::key()` stores: `strtolower($namespace . $key)`.
            let stored = "v2:default-cache-mariadb:appwrite:console15x::collection:projects:p1";
            let value = php_std::Value::from("cached by PHP");
            assert!(backing.save(stored, &value, "h", 0).await.unwrap());
            assert_eq!(cache.load(&document, 60, "h").await.unwrap(), Some(value.clone()));
            assert!(cache.save(&document, &value, "rust", 0).await.unwrap());
            assert_eq!(backing.load(stored, 60, "rust").await.unwrap(), Some(value));
            assert!(cache.purge(&document, "").await.unwrap());
            assert_eq!(backing.load(stored, 60, "h").await.unwrap(), None, "a Rust purge drops PHP's entry");
        });
    }

    /// What a hook on the platform databases heard: the documents purged.
    #[derive(Default)]
    struct Purges(std::sync::Mutex<Vec<String>>);

    #[async_trait::async_trait]
    impl utopia_database::hook::Lifecycle for Purges {
        async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
            if let utopia_database::event::Domain::DocumentPurged { collection, id } = event {
                self.0.lock().unwrap().push(format!("{collection}/{id}"));
            }
            Ok(())
        }
    }

    /// An edition's platform hooks are on every platform database, the console project's
    /// included, and on no project's.
    #[test]
    fn the_editions_platform_hooks_hear_every_platform_database() {
        filters::tests::serial(async {
            let purges = Arc::new(Purges::default());
            let databases = databases().await.with_platform_hooks(vec![Hook::lifecycle(purges.clone())]);
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();

            databases.platform(Databases::unchecked()).unwrap().purge_cached_document("projects", "p1").await.unwrap();
            databases.platform(Databases::unchecked()).unwrap().purge_cached_document("keys", "k1").await.unwrap();
            databases
                .project(&Project::empty(), Databases::unchecked())
                .unwrap()
                .purge_cached_document("teams", "t1")
                .await
                .unwrap();
            databases
                .project(&project, Databases::unchecked())
                .unwrap()
                .purge_cached_document("users", "u1")
                .await
                .unwrap();

            assert_eq!(*purges.0.lock().unwrap(), ["projects/p1", "keys/k1", "teams/t1"]);
        });
    }

    /// An edition's platform cache writer timeout is the platform database's alone: project
    /// databases, and the platform database of an edition that sets none, keep the default.
    #[test]
    fn the_editions_cache_writer_timeout_is_the_platform_databases_alone() {
        filters::tests::serial(async {
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();

            let ce = databases().await;
            assert_eq!(
                ce.platform(Databases::unchecked()).unwrap().cache_writer_timeout(),
                utopia_database::cache::Scope::WRITER_TIMEOUT
            );

            let databases = databases().await.with_platform_cache_writer_timeout(Some(60));
            assert_eq!(databases.platform(Databases::unchecked()).unwrap().cache_writer_timeout(), 60);
            assert_eq!(
                databases.project(&Project::empty(), Databases::unchecked()).unwrap().cache_writer_timeout(),
                60
            );
            assert_eq!(
                databases.project(&project, Databases::unchecked()).unwrap().cache_writer_timeout(),
                utopia_database::cache::Scope::WRITER_TIMEOUT
            );
        });
    }

    /// Cloud's rewrite of one tenant's `startsWith('wamid', 'model-call:...')` + `limit(1)`
    /// (`Database::applyOverrides()`): an order on `timestamp`, so MySQL ranges the `wamid`
    /// index instead of walking the primary key for the default `ORDER BY _id`.
    struct OrderModelCalls;

    #[async_trait::async_trait]
    impl utopia_database::hook::Queries for OrderModelCalls {
        async fn rewrite(
            &self,
            _event: Event,
            collection: &utopia_database::Collection,
            mut queries: Vec<utopia_database::Query>,
        ) -> utopia_database::Result<Vec<utopia_database::Query>> {
            use utopia_query::Method;
            let lookup = queries.iter().any(|q| q.method() == Method::StartsWith && q.attribute() == "wamid");
            let single = queries
                .iter()
                .any(|q| q.method() == Method::Limit && matches!(q.value(), Some(php_std::Value::Int(1))));
            if collection.id() == "messages" && lookup && single {
                queries.push(utopia_database::Query::order_asc("timestamp", None));
            }
            Ok(queries)
        }
    }

    /// The statements a database ran.
    #[derive(Default)]
    struct Statements(std::sync::Mutex<Vec<String>>);

    impl Statements {
        /// The reads of `messages` run since the last call, without the comments that lead them.
        fn take_finds(&self) -> Vec<String> {
            let mut statements = self.0.lock().unwrap();
            let finds = statements
                .iter()
                .filter_map(|s| s.find("SELECT").map(|start| s[start..].to_owned()))
                .filter(|s| s.contains("_messages`"))
                .collect();
            statements.clear();
            finds
        }
    }

    impl utopia_database::hook::Transform for Statements {
        fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
            self.0.lock().unwrap().push(query.clone());
            Ok(query)
        }
    }

    /// A `messages` collection on `db` whose lowest `_id` is the later of two model calls.
    async fn seed_messages(db: &Database) {
        use utopia_database::{Attribute, Collection, Document, Index};
        db.create(None).await.unwrap();
        let messages = Collection::create(
            "messages",
            "messages",
            vec![Attribute::string("wamid", 255), Attribute::integer("timestamp")],
            vec![Index::key("wamid", ["wamid"], vec![None], vec![None]).unwrap()],
            Some(vec!["read(\"any\")".to_owned()]),
            false,
            utopia_database::Array::new(),
        )
        .unwrap();
        db.create_collection(messages).await.unwrap();
        for (id, wamid, timestamp) in
            [("late", "model-call:a", 30), ("early", "model-call:b", 10), ("other", "wamid.x", 5)]
        {
            let mut document = Document::default();
            document.put("$id", Value::from(id));
            document.put("wamid", Value::from(wamid));
            document.put("timestamp", Value::Int(timestamp));
            db.create_document("messages", document).await.unwrap();
        }
    }

    /// A user read again through the cache is the same kept copy, so it is typed once; a write
    /// makes a new copy, typed anew.
    #[test]
    fn a_cached_user_is_typed_once_per_kept_copy() {
        filters::tests::serial(async {
            use super::documents::{typed_user, typed_user_kept};
            use utopia_database::{Attribute, Collection, Document};
            // No statement timeout: SQLite has none.
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let databases = databases_with(cache, "_console", std::time::Duration::ZERO).await;
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();
            let db = databases.project(&project, Databases::unchecked()).unwrap();
            db.create(None).await.unwrap();
            let users = Collection::create(
                "users",
                "users",
                vec![Attribute::string("name", 255)],
                Vec::new(),
                Some(vec!["read(\"any\")".to_owned()]),
                false,
                utopia_database::Array::new(),
            )
            .unwrap();
            db.create_collection(users).await.unwrap();
            let mut user = Document::default();
            user.put("$id", Value::from("memo-u1"));
            user.put("name", Value::from("Ada"));
            db.create_document("users", user).await.unwrap();
            let read = || async { db.get_document("users", "memo-u1", Vec::new(), false).await.unwrap() };

            read().await;
            let (first, second) = (read().await, read().await);
            assert!(first.as_array().shares(second.as_array()), "a kept copy is read as the same elements");
            assert_eq!(typed_user(&first).name.as_deref(), Some("Ada"));
            assert!(typed_user_kept(&second), "the second read finds the first's typed user");
            assert_eq!(typed_user(&second).name.as_deref(), Some("Ada"));

            let mut changed = second.clone();
            changed.put("name", Value::from("Grace"));
            db.update_document("users", "memo-u1", changed).await.unwrap();
            let updated = read().await;
            assert!(!typed_user_kept(&updated), "a write makes a new copy");
            assert_eq!(typed_user(&updated).name.as_deref(), Some("Grace"));
            let (third, fourth) = (read().await, read().await);
            assert!(third.as_array().shares(fourth.as_array()));
            assert_eq!(typed_user(&third).name.as_deref(), Some("Grace"));
            assert!(typed_user_kept(&fourth), "the new copy's typed user, found again");
            assert!(!typed_user_kept(&second), "and not the old one's");
        });
    }

    /// An edition's project hooks are on the project's database and on each database it keeps
    /// its collections in, on the project's server or a dedicated one: a query hook there rewrites a read before it is planned, so the
    /// statement orders by what the hook asked for ahead of the `_id` tie break, and the row
    /// read is the one PHP's rewritten read returns.
    #[test]
    fn the_editions_project_hooks_rewrite_every_project_database_read() {
        filters::tests::serial(async {
            use utopia_database::adapter::sql::Sql;
            use utopia_database::{Document, PermissionType, Query};
            let statements = Arc::new(Statements::default());
            // No statement timeout: SQLite has none.
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let databases =
                databases_with(cache, "_console", std::time::Duration::ZERO).await.with_project_hooks(vec![
                    Hook::queries(Arc::new(OrderModelCalls)),
                    Hook::transform(statements.clone()),
                ]);
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();

            let db = databases.project(&project, Databases::unchecked()).unwrap();
            seed_messages(&db).await;
            let ids = |documents: Vec<Document>| documents.iter().map(|d| d.id().to_owned()).collect::<Vec<_>>();
            let lookup = || vec![Query::starts_with("wamid", "model-call:"), Query::limit(1)];
            statements.take_finds();

            let unhooked = db.skip_query_hooks(db.find("messages", lookup(), PermissionType::Read)).await.unwrap();
            assert_eq!(ids(unhooked), ["late"], "the lowest _id");
            let sql = statements.take_finds();
            assert_eq!(sql.len(), 1, "{sql:?}");
            assert!(sql[0].ends_with("ORDER BY `_id` ASC LIMIT ? OFFSET ?"), "{}", sql[0]);

            let tenant =
                databases.tenant("", &project, Databases::unchecked()).unwrap().expect("on the project's server");
            let adapter = Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory());
            let adapter: Arc<dyn Adapter> = Arc::new(adapter.await.unwrap());
            let dedicated = databases
                .dedicated(adapter, Engine::Sqlite, "default", "dedicated", &project, Databases::unchecked())
                .unwrap();
            seed_messages(&dedicated).await;
            statements.take_finds();
            for db in [&db, &tenant, &dedicated] {
                let found = db.find("messages", lookup(), PermissionType::Read).await.unwrap();
                assert_eq!(ids(found), ["early"], "the earliest timestamp");
                let sql = statements.take_finds();
                assert_eq!(sql.len(), 1, "{sql:?}");
                assert!(sql[0].contains("WHERE `wamid` LIKE ?"), "{}", sql[0]);
                assert!(sql[0].ends_with("ORDER BY `timestamp` ASC, `_id` ASC LIMIT ? OFFSET ?"), "{}", sql[0]);
            }

            // Any other shape is read as the caller wrote it.
            let lookup = vec![Query::starts_with("wamid", "model-call:"), Query::limit(2)];
            let found = db.find("messages", lookup, PermissionType::Read).await.unwrap();
            assert_eq!(ids(found), ["late", "early"]);
            let sql = statements.take_finds();
            assert!(sql[0].ends_with("ORDER BY `_id` ASC LIMIT ? OFFSET ?"), "{}", sql[0]);
        });
    }

    /// An edition's tenant hooks are on the databases of that tenant alone: its project
    /// database and each database it keeps its collections in on shared tables. Another
    /// tenant on the same tables, and a dedicated database (no tenant, as PHP's `getTenant()`
    /// is null there), read as the caller wrote it.
    #[test]
    fn the_editions_tenant_hooks_rewrite_only_that_tenants_reads() {
        filters::tests::serial(async {
            use utopia_database::adapter::sql::Sql;
            use utopia_database::{Document, PermissionType, Query};
            let statements = Arc::new(Statements::default());
            // No statement timeout: SQLite has none.
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let mut databases = databases_with(cache, "_console", std::time::Duration::ZERO)
                .await
                .with_project_hooks(vec![Hook::transform(statements.clone())])
                .with_tenant_hooks(HashMap::from([(7, vec![Hook::queries(Arc::new(OrderModelCalls))])]));
            // Each tenant on shared tables of its own pool: SQLite refuses a second tenant's
            // collection on tables another tenant created.
            databases.pools.insert("database_db_other".to_owned(), sqlite_pool("database_db_other").await);
            databases.shared_tables = vec!["database_db_main".to_owned(), "database_db_other".to_owned()];
            let project = |id: &str, sequence: &str, database: &str| {
                let mut project = Project::empty();
                project.id = id.to_owned();
                project.sequence = sequence.to_owned();
                project.database = database.to_owned();
                project
            };
            let (hooked, other) = (project("p1", "7", "database_db_main"), project("p2", "8", "database_db_other"));
            let ids = |documents: Vec<Document>| documents.iter().map(|d| d.id().to_owned()).collect::<Vec<_>>();
            let lookup = || vec![Query::starts_with("wamid", "model-call:"), Query::limit(1)];

            let db = databases.project(&hooked, Databases::unchecked()).unwrap();
            assert!(db.shared_tables());
            seed_messages(&db).await;
            let tenant =
                databases.tenant("", &hooked, Databases::unchecked()).unwrap().expect("on the project's server");
            statements.take_finds();
            for db in [&db, &tenant] {
                let found = db.find("messages", lookup(), PermissionType::Read).await.unwrap();
                assert_eq!(ids(found), ["early"], "the earliest timestamp");
                let sql = statements.take_finds();
                assert_eq!(sql.len(), 1, "{sql:?}");
                assert!(sql[0].contains("WHERE `wamid` LIKE ? ESCAPE"), "{}", sql[0]);
                assert!(sql[0].contains("`table_main`._tenant IN (?)"), "{}", sql[0]);
                assert!(sql[0].ends_with("ORDER BY `timestamp` ASC, `_id` ASC LIMIT ? OFFSET ?"), "{}", sql[0]);
            }

            let db = databases.project(&other, Databases::unchecked()).unwrap();
            assert!(db.shared_tables());
            seed_messages(&db).await;
            statements.take_finds();
            let found = db.find("messages", lookup(), PermissionType::Read).await.unwrap();
            assert_eq!(ids(found), ["late"], "another tenant: the lowest _id");
            let sql = statements.take_finds();
            assert_eq!(sql.len(), 1, "{sql:?}");
            assert!(sql[0].ends_with("ORDER BY `_id` ASC LIMIT ? OFFSET ?"), "{}", sql[0]);

            let adapter = Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory());
            let adapter: Arc<dyn Adapter> = Arc::new(adapter.await.unwrap());
            let dedicated = databases
                .dedicated(adapter, Engine::Sqlite, "default", "dedicated", &hooked, Databases::unchecked())
                .unwrap();
            seed_messages(&dedicated).await;
            statements.take_finds();
            let found = dedicated.find("messages", lookup(), PermissionType::Read).await.unwrap();
            assert_eq!(ids(found), ["late"], "a dedicated database has no tenant");
            let sql = statements.take_finds();
            assert!(sql[0].ends_with("ORDER BY `_id` ASC LIMIT ? OFFSET ?"), "{}", sql[0]);
        });
    }

    /// A pool with no hostname of its own keeps its name, as CE's factory
    /// names it.
    #[test]
    fn a_pool_without_a_hostname_is_named_after_itself() {
        filters::tests::serial(async {
            let hostnames = HashMap::from([("console".to_owned(), "mariadb".to_owned())]);
            let databases = databases().await.with_hostnames(hostnames);
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();
            let db = databases.project(&project, Databases::unchecked()).unwrap();
            assert_eq!(
                db.cache_keys("users", Some("u1"), &[]).await.unwrap().1,
                "default-cache-database_db_main:appwrite:_7::collection:users:u1"
            );
        });
    }

    #[test]
    fn database_health_collects_failures_alongside_a_working_sqlite_pool() {
        filters::tests::serial(async {
            let mut databases = databases().await;
            let healthy = databases.health(vec!["console".into()]).await.unwrap();
            assert_eq!(healthy[0].0, "console");

            // A successful Console ping cannot mask a failed connection or a missing pool.
            let pool = utopia_pools::Pool::new(
                utopia_pools::Channel::new(),
                "database_down",
                1,
                || async { Err::<Pooled, _>(std::io::Error::other("private driver detail")) },
                1.0,
            )
            .unwrap();
            databases.pools.insert("database_down".into(), Connections { pool });
            let names = ["database_down", "console", "database_missing"].map(String::from);
            let error = databases.health(names.into()).await.unwrap_err();
            assert_eq!(error.kind, ErrorType::GeneralServerError);
            assert_eq!(error.status(), 500);
            assert_eq!(error.message, "DB failure on: database_down, database_missing");
            assert_eq!(error.public_message(), "Server Error");
        });
    }

    /// Cloud's dedicated database (`Factory::tenant()` on a DSN with a user): its tables carry
    /// no namespace and its rows no tenant, its cache name carries the host and catalog, and
    /// the adapter reports the DSN's host, so PHP caches a document under
    /// `dedicated-<host>-<path>-cache-<host>:<schema>:::collection:<table>:<id>`.
    #[test]
    fn a_dedicated_database_is_keyed_as_php_keys_it() {
        filters::tests::serial(async {
            use utopia_database::adapter::sql::{Engine, Sql};
            // No statement timeout: SQLite has none.
            let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let mut databases = databases_with(cache.clone(), "_console", std::time::Duration::ZERO).await;
            let dedicated = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
            let _ = databases.dedicated_cache.set(dedicated.clone());
            let host = "db-0123456789ab.fra.example.net";
            let config = utopia_database::adapter::sql::driver::Config::memory().hostname(host);
            let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, config).await.unwrap());
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();
            let cache_name = format!("dedicated-{host}-default");
            let db = databases
                .dedicated(adapter, Engine::MySql, "default", &cache_name, &project, Databases::unchecked())
                .unwrap();
            assert!(Arc::ptr_eq(&db.cache(), &dedicated));
            // A project with its own namespace on a shared server still uses the ordinary cache.
            for shared in [false, true] {
                if shared {
                    databases.shared_tables.push(project.database.clone());
                }
                let tenant = databases.tenant("", &project, Databases::unchecked()).unwrap().unwrap();
                assert_eq!(tenant.shared_tables(), shared);
                assert!(Arc::ptr_eq(&tenant.cache(), &cache));
            }
            assert_eq!(db.namespace(), "");
            assert!(!db.shared_tables());
            assert!(db.replays_reads(), "a dedicated database replays a read that lost its connection");
            assert_eq!(
                db.cache_keys("database_1_collection_2", Some("d1"), &[]).await.unwrap().1,
                format!("{cache_name}-cache-{host}:default:::collection:database_1_collection_2:d1")
            );
        });
    }

    /// The keys PHP's `Factory` databases give (`getCacheKeys()` and
    /// `getQueryCacheKey()` with Appwrite's filters): the cache is shared, so
    /// they must be the same. The hashes cover the filters' signatures, which
    /// `filters::tests::signatures_match_the_php_source` pins to PHP's source.
    /// Serialized with the filters' registrations ([`filters::tests::serial`]).
    #[test]
    fn cache_keys_match_php() {
        filters::tests::serial(async {
            let databases = databases().await;
            let authorization = Databases::unchecked();
            let platform = databases.platform(authorization.clone()).unwrap();
            let mut project = Project::empty();
            project.id = "p1".to_owned();
            project.sequence = "7".to_owned();
            project.database = "database_db_main".to_owned();
            let db = databases.project(&project, authorization).unwrap();

            let keys = |k: (String, String, String)| [k.0, k.1, k.2];
            assert_eq!(
                keys(platform.cache_keys("projects", Some("p1"), &[]).await.unwrap()),
                [
                    "default-cache-console:appwrite:_console::collection:projects",
                    "default-cache-console:appwrite:_console::collection:projects:p1",
                    "default-cache-console:appwrite:_console::collection:projects:p1:b4ceb0c9ed5d1654cfe37dd5745a1896",
                ]
            );
            assert_eq!(
                keys(db.cache_keys("users", Some("u1"), &[]).await.unwrap()),
                [
                    "default-cache-database_db_main:appwrite:_7::collection:users",
                    "default-cache-database_db_main:appwrite:_7::collection:users:u1",
                    "default-cache-database_db_main:appwrite:_7::collection:users:u1:b4ceb0c9ed5d1654cfe37dd5745a1896",
                ]
            );
            let selects = ["name".to_owned(), "$id".to_owned()];
            assert_eq!(
                db.cache_keys("users", Some("u1"), &selects).await.unwrap().2,
                "default-cache-database_db_main:appwrite:_7::collection:users:u1:7c170b98a24eab9a07b320c0b9ef58fe"
            );
            assert_eq!(
                db.query_cache_key("users", None).await.unwrap(),
                "default-cache-database_db_main:appwrite:_7::collection:users:query"
            );
            // PHP memoises the hash on whether any filter is active, so a read
            // skipping the sub-queries shares the field of a full read.
            let skipped = filters::names(filters::USERS_SUBQUERIES);
            let (_, _, hash) =
                db.skip_filters(Some(skipped.as_slice()), db.cache_keys("users", Some("u1"), &[])).await.unwrap();
            assert_eq!(
                hash,
                "default-cache-database_db_main:appwrite:_7::collection:users:u1:b4ceb0c9ed5d1654cfe37dd5745a1896"
            );
        });
    }
}
