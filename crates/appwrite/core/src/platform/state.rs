//! Process-wide state: pools, caches, publishers and static data.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use utopia_cache::Cache;
use utopia_cache::redis::aio::{ConnectionManager, ConnectionManagerConfig};
use utopia_database::adapter::mongo::Mongo;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::driver::Config as DriverConfig;
use utopia_database::adapter::sql::{Engine, Sql};

use super::pwned::Pwned;
use super::{Hooks, Route, Timelimit};
use crate::assets;
use crate::bus::Bus;
use crate::config::{Config, DatabaseDsn, RedisDsn, RedisServers};
use crate::database::project::ProjectStore;
use crate::database::{Connections, Databases, Product, Project};
use crate::geo::Geo;
use crate::locale::Translations;
use crate::shadow::{Blocked, ReadOnlyCache, Shadow};
use crate::telemetry::HttpInstruments;
use utopia_database::{Authorization, Database};
use utopia_telemetry::{Counter, NoTelemetry, Telemetry};

pub(super) async fn check_pubsub_health(pubsub: Option<ConnectionManager>) -> crate::Result<()> {
    // Cloud's disabled PubSub adapter acknowledges ping without a connection.
    let Some(mut connection) = pubsub else { return Ok(()) };
    // The Redis response timeout starts after the manager finishes reconnecting.
    // Bound the whole health check to PHP's default Redis timeout.
    let ping = utopia_cache::redis::cmd("PING");
    let reply = utopia_async::timeout(Duration::from_secs(3), ping.query_async::<String>(&mut connection)).await;
    if matches!(reply, Ok(Ok(value)) if value == "PONG") {
        return Ok(());
    }
    Err(crate::Error::with_message(crate::ErrorType::GeneralServerError, "Pubsub failure on: pubsub"))
}

/// Without a DSN, or with one that does not parse, every query of the executions fails as PHP's
/// does.
fn executions_client(dsn: &str) -> Result<utopia_clickhouse::Client, String> {
    if dsn.is_empty() {
        return Err("Execution ClickHouse connection is not configured".to_owned());
    }
    utopia_clickhouse::Client::from_dsn(dsn).map_err(|error| {
        let reason = format!("Invalid execution ClickHouse DSN: {error}");
        tracing::warn!(reason, "the executions store is unavailable");
        reason
    })
}

fn usage_health_client(config: &Config) -> Option<utopia_clickhouse::Client> {
    let dsn = if config.edition == "cloud" {
        utopia_system::env("_APP_CONNECTIONS_DB_USAGE")?
    } else if config.usage_stats {
        crate::config::usage_dsn()
    } else {
        return None;
    };
    let parsed = utopia_dsn::Dsn::parse(&dsn).ok()?;
    // PHP requires explicit credentials, port and database for this adapter.
    parsed.user()?;
    parsed.password()?;
    parsed.port()?;
    if parsed.path().iter().all(|byte| *byte == b'/') {
        return None;
    }
    utopia_clickhouse::Client::from_dsn(&dsn).ok()
}

/// Shared state, created once at startup.
pub struct State {
    pub config: Config,
    pub databases: Arc<Databases>,
    pub projects: ProjectStore,
    pub cache: Arc<Cache>,
    /// Publishes onto the queues the workers consume, through [`Hooks::broker`]'s broker or
    /// CE's Redis one.
    pub publisher: crate::queue::Publisher,
    /// Redis pub/sub for realtime fan-out (`PUBLISH realtime`); `None` for
    /// a `none://` connection, which publishes nothing ([`State::publish`]).
    pub pubsub: Option<ConnectionManager>,
    pub lock: crate::locking::Locking,
    /// Redis for the abuse limits (PHP's `timelimit` pool); `None` for a
    /// `none://` connection, which counts nothing (PHP's `TimeLimit\None`).
    pub abuse: Option<ConnectionManager>,
    timelimit: Option<Timelimit>,
    pub translations: Translations,
    pub(crate) phone_codes: Option<Vec<crate::locale::phones::CallingCode>>,
    pub(crate) country_codes: Option<Vec<String>>,
    pub(crate) eu_codes: Option<Vec<String>>,
    pub(crate) continent_codes: Option<Vec<String>>,
    pub(crate) locale_currencies: Option<Vec<crate::locale::currencies::Currency>>,
    pub(crate) locale_languages: Option<Vec<crate::locale::languages::Language>>,
    pub runtime_stages: crate::runtimes::Stages,
    /// `None` when the image does not carry the catalog.
    pub site_frameworks: Option<Vec<crate::sites::Framework>>,
    pub(crate) site_templates: Option<Vec<crate::sites::Template>>,
    pub(crate) compute: Option<crate::compute::Catalogs>,
    pub(crate) organization_scopes: Option<Vec<crate::console::Scope>>,
    pub(crate) avatars: crate::avatars::Catalogs,
    pub(crate) console_variables: Option<crate::console::variables::Settings>,
    pub project_scopes: Option<Vec<crate::console::Scope>>,
    pub(crate) locale_codes: Option<Vec<crate::locale::codes::Code>>,
    /// The video codecs this instance encodes.
    pub(crate) video_codecs: Vec<String>,
    pub switches: crate::switches::Switches,
    pub dictionary: HashSet<String>,
    pub geo: Geo,
    pub pwned: Pwned,
    pub hooks: Arc<dyn Hooks>,
    /// The edition's listeners ([`Hooks::listeners`]).
    pub bus: Arc<Bus>,
    /// The hostnames whose certificate this process has seen to, or found
    /// it need not (PHP's `certifiedDomains` table).
    pub certified: std::sync::Mutex<HashSet<String>>,
    /// Shadow mode (`_APP_RUST_SHADOW=enabled`): reads only, nothing
    /// written, published or scheduled ([`crate::shadow`]).
    pub shadow: Option<Arc<Shadow>>,
    /// Where the pools, cache and requests record metrics.
    pub telemetry: Arc<dyn Telemetry>,
    pub http: HttpInstruments,
    /// `shadow.dry_runs`, by [`crate::shadow::Outcome`].
    pub dry_runs: Counter,
    /// Confirmed Cloud creates and updates eligible for verification, before sampling.
    pub eligible_creates: Counter,
    /// Temporary Cloud create and update readbacks by operation, verdict and skip reason.
    pub create_readbacks: Counter,
    /// `databases.transactions.commits`, by [`crate::telemetry::CommitState`].
    pub transaction_commits: crate::telemetry::TransactionCommits,
    /// `databases.transactions.events.duration`.
    pub(crate) commit_events: crate::telemetry::CommitEvents,
    /// Concurrent after-send writer checks. Leave room for foreground requests.
    pub readback_readers: Arc<utopia_async::sync::Semaphore>,
    /// `shadow.dry_run.results`, by [`crate::shadow::WriteResult`].
    pub dry_run_results: Counter,
    /// `rust.writes.results`, by [`crate::shadow::WriteResult`]: a live process's writes.
    pub write_results: Counter,
    /// Optional per-stage results for the Sydney shadow execution list.
    pub execution_list_reads: Option<Counter>,
    /// `unported.requests` ([`crate::unported`]).
    pub unported: Counter,
    /// The database connections each project's lists hold ([`crate::share`]).
    pub shares: crate::share::Shares,
    pub(crate) compute_lists: Option<Arc<crate::share::ComputeLists>>,
    /// `fallback.requests` ([`crate::fallback`]).
    pub fallback: Counter,
    /// The work done after the answers, which a stopping process finishes ([`crate::jobs`]).
    pub jobs: crate::jobs::Jobs,
    /// The users whose sessions are being cleaned up ([`crate::cleanups`]).
    pub cleanups: crate::cleanups::Cleanups,
    /// The CPU profiler `config.profiling` asks for, running for as long as the state lives.
    pub profiler: Option<crate::profiling::Profiler>,
    /// How long ready tasks wait for a runtime thread ([`crate::telemetry::RuntimeDelay`]).
    pub runtime_delay: Option<crate::telemetry::RuntimeDelay>,
    /// How long the cache's connection takes next to a spare one ([`crate::telemetry::CacheConnections`]).
    pub cache_connections: Option<crate::telemetry::CacheConnections>,
    pub(crate) cache_health: Option<crate::cache_health::Connections>,
    /// The ClickHouse of `config.executions_dsn`, which keeps the executions of functions and
    /// sites, or why there is none.
    pub executions: Result<utopia_clickhouse::Client, String>,
    /// Reuse the usage HTTP pool across probes without sharing execution storage settings.
    pub(super) usage_health: Option<utopia_clickhouse::Client>,
}

pub type BootError = Box<dyn std::error::Error + Send + Sync>;

/// The connected backends a [`State`] is made of.
pub struct Backends {
    /// The cache's adapter, without the cache namespace
    /// ([`State::with_backends`] applies it).
    pub cache: Arc<dyn utopia_cache::DynAdapter>,
    /// Redis for the abuse limits, `None` when they count nothing.
    pub abuse: Option<ConnectionManager>,
    /// Redis for locks.
    pub locks: ConnectionManager,
    /// Redis for realtime pub/sub, `None` when nothing is published.
    pub pubsub: Option<ConnectionManager>,
    /// Redis for the queues, `None` when they are on another broker. Unused when
    /// [`Hooks::broker`] supplies one.
    pub queue: Option<ConnectionManager>,
    /// Database pools by name (`console`, `database_<name>`).
    pub pools: HashMap<String, Connections>,
}

impl Databases {
    /// Open the platform, project and product pools for a read-only worker.
    /// The caller supplies its cache and registers any edition-specific filters.
    pub async fn for_worker(config: &Config, cache: Arc<Cache>, telemetry: &dyn Telemetry) -> Result<Self, BootError> {
        let (pools, products) = State::database_pools(config, telemetry).await?;
        let engines = connection_engines(&pools).await;
        let hostnames =
            if config.connection_hostnames { connection_hostnames(&config.databases) } else { HashMap::new() };
        let databases = Self::new(
            pools,
            cache,
            &config.platform_namespace,
            &config.filters_path,
            config.shared_tables.clone(),
            config.statement_timeout,
        )
        .with_hostnames(hostnames)
        .with_engines(engines);
        let _ = databases.products.set(products);
        Ok(databases)
    }
}

impl State {
    /// Open the acting project's database for a request or its shutdown hooks.
    pub fn request_database(
        &self,
        route: &Route,
        project: &Project,
        authorization: Arc<Authorization>,
    ) -> crate::Result<Database> {
        if self.hooks.use_platform_database(route, project, &self.config.region) {
            return self.databases.platform_for_project(authorization);
        }
        self.databases.project(project, authorization)
    }

    /// Subscription patterns available to function writes on this server.
    pub fn function_event_catalog(&self) -> Option<&serde_json::Map<String, serde_json::Value>> {
        self.compute.as_ref()?.events.as_ref()
    }

    /// Counts an execution's job that could not be published, by the `step` it belongs to.
    pub(crate) fn execution_publish_failed(&self, step: &'static str) {
        tracing::error!(step, "execution publish failed");
        self.telemetry
            .counter("functions.execution.publish.failures", None, None)
            .add(1, &[("step", utopia_telemetry::Value::from(step))]);
    }

    async fn database_pools(
        config: &Config,
        telemetry: &dyn Telemetry,
    ) -> Result<(HashMap<String, Connections>, HashMap<String, Product>), BootError> {
        // Database pools, de-duplicated by server so that `console` and
        // `database_db_main` share connections on single-server installs.
        let mut by_server: HashMap<String, Connections> = HashMap::new();
        let mut pools: HashMap<String, Connections> = HashMap::new();
        let mut console: Option<Connections> = None;
        for dsn in &config.databases {
            let engine = backend_of(&dsn.scheme).ok_or_else(|| {
                format!(
                    "database '{}' uses '{}'; the Rust API supports mariadb, mysql, postgresql and mongodb",
                    dsn.name, dsn.scheme
                )
            })?;
            // The scheme too: a pool keeps the engine it was made with.
            let server = format!("{}://{}:{}/{}@{}", dsn.scheme, dsn.host, dsn.port, dsn.database, dsn.user);
            let connections = match by_server.get(&server) {
                Some(c) => c.clone(),
                None => {
                    // The first database is the console's.
                    let name = if console.is_none() { "console".to_owned() } else { format!("database_{}", dsn.name) };
                    let c = connect(dsn, &name, engine, config.db_pool_size, telemetry).await?;
                    by_server.insert(server, c.clone());
                    c
                }
            };
            if console.is_none() {
                console = Some(connections.clone());
            }
            pools.insert(format!("database_{}", dsn.name), connections);
        }
        let console = console.ok_or("no database configured")?;
        let mut products = HashMap::new();
        for product in &config.product_databases {
            for dsn in &product.databases {
                let name = format!("{}_{}", product.name, dsn.name);
                let engine = backend_of(&dsn.scheme).ok_or_else(|| {
                    format!("database '{name}' uses '{}', which the Rust API does not support", dsn.scheme)
                })?;
                products.insert(
                    name.clone(),
                    Product {
                        connections: lazy(dsn, &name, engine, config.db_pool_size, telemetry)?,
                        schema: (engine == Backend::Mongo && !dsn.database.is_empty()).then(|| dsn.database.clone()),
                        shared_tables: product.shared_tables.contains(&name),
                        schemaless: product.name == "documentsdb",
                        warm: Default::default(),
                    },
                );
            }
        }
        pools.insert("console".to_owned(), console);

        Ok((pools, products))
    }

    /// Connects to Redis and the databases and loads static data.
    pub async fn new(config: Config, hooks: Arc<dyn Hooks>) -> Result<Self, BootError> {
        Self::new_with_telemetry(config, hooks, None).await
    }

    /// Starts a platform using an existing telemetry backend when the caller owns its lifecycle.
    pub async fn new_with_telemetry(
        config: Config,
        hooks: Arc<dyn Hooks>,
        telemetry: Option<Arc<dyn Telemetry>>,
    ) -> Result<Self, BootError> {
        assets::verify(&config.asset(""))?;
        Self::connect(config, hooks, telemetry).await
    }

    /// [`State::new_with_telemetry`] for a worker whose image does not carry the API's files: a list that is
    /// missing is empty.
    pub async fn connect(
        config: Config,
        hooks: Arc<dyn Hooks>,
        telemetry: Option<Arc<dyn Telemetry>>,
    ) -> Result<Self, BootError> {
        // It signs tokens, so it does not start without a signing key.
        crate::config::signing_keys(&utopia_system::env_raw)?;
        let redis = RedisConnections::open(&config.redis, config.redis_connections).await?;
        let telemetry = telemetry.unwrap_or_else(|| crate::telemetry::from_config(&config));
        let shadow = Shadow::from_env()?;

        let (pools, products) = Self::database_pools(&config, &*telemetry).await?;

        let mut dedicated = None;
        let mut cache_health = None;
        let mut timed = None;
        let backends = Backends {
            cache: match redis.cache {
                Some(connection) => {
                    let client = redis_client(&config.redis.cache.url())?;
                    let serving: Vec<_> = connection
                        .connections()
                        .iter()
                        .cloned()
                        .map(|manager| crate::cache_health::ServingConnection::new(manager, client.clone()))
                        .collect();
                    if config.telemetry_endpoint.is_some() {
                        timed = Some((serving[0].clone(), client));
                    }
                    let (connection, health) = crate::telemetry::CountedConnection::pool(
                        &serving,
                        &config.redis.cache.host,
                        config.redis.cache.port,
                        telemetry.clone(),
                    );
                    cache_health = Some(health);
                    if shadow.is_none() {
                        dedicated = dedicated_cache(connection.clone(), &config);
                    }
                    redis_cache(connection, 0)
                }
                None => Arc::new(utopia_cache::None),
            },
            abuse: redis.abuse,
            locks: redis.locks,
            pubsub: redis.pubsub,
            queue: redis.queue,
            pools,
        };
        let state = Self::with_backends(config, hooks, shadow, backends).await?;
        if let Some(dedicated) = dedicated {
            let _ = state.databases.dedicated_cache.set(dedicated);
        }
        let _ = state.databases.products.set(products);
        let mut state = state.with_telemetry(telemetry);
        state.cache_health = cache_health;
        state.profiler = crate::profiling::start(state.config.profiling.as_ref());
        state.runtime_delay = Some(crate::telemetry::RuntimeDelay::start(&*state.telemetry));
        state.cache_connections = timed
            .map(|(serving, client)| crate::telemetry::CacheConnections::start(&*state.telemetry, serving, client));
        Ok(state)
    }

    /// The ordinary limiter store. Clones share the same circuit across requests.
    pub fn timelimit(&self) -> Option<Timelimit> {
        self.timelimit.clone()
    }

    /// Records the cache's, limiter's, requests' and shadow mode's metrics with `telemetry`; pools take theirs in
    /// [`State::new`].
    pub fn with_telemetry(mut self, telemetry: Arc<dyn Telemetry>) -> Self {
        self.cache.set_telemetry(telemetry.clone());
        if let Some(store) = &self.timelimit {
            store.set_telemetry(telemetry.clone());
        }
        if let Some(cache) = self.databases.dedicated_cache.get() {
            cache.set_telemetry(telemetry.clone());
        }
        self.http = HttpInstruments::new(&*telemetry);
        if !self.is_shadow() && utopia_system::env("_APP_RUST_DOCUMENT_LIST_408").as_deref() == Some("1") {
            self.http.list_timeouts = Some(telemetry.counter("document.list.timeouts", Some("{request}"), None));
        }
        self.dry_runs = dry_runs(&*telemetry);
        self.eligible_creates = eligible_creates(&*telemetry);
        self.create_readbacks = create_readbacks(&*telemetry);
        self.transaction_commits = crate::telemetry::TransactionCommits::new(&*telemetry);
        self.commit_events = crate::telemetry::CommitEvents::new(&*telemetry);
        self.dry_run_results = dry_run_results(&*telemetry);
        self.write_results = write_results(&*telemetry);
        self.unported = unported(&*telemetry);
        self.shares = crate::share::Shares::with_percent(&*telemetry, self.config.db_project_share_percent);
        self.compute_lists = (!self.is_shadow() && self.config.telemetry_endpoint.is_some())
            .then(|| Arc::new(crate::share::ComputeLists::new(&*telemetry)));
        self.fallback = fallback(&*telemetry);
        if let Some(shadow) = &self.shadow {
            shadow.set_telemetry(&*telemetry);
        }
        self.execution_list_reads = if self.shadow.is_some()
            && self.config.region == "syd"
            && utopia_system::env("_APP_RUST_EXECUTION_LIST_DIAGNOSTIC").as_deref() == Some("enabled")
        {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let counter = telemetry.counter("shadow.execution.list.reads", None, None);
                // Establish a baseline for rare failures before the first observed error.
                for stage in ["cursor", "page", "count"] {
                    for outcome in ["ok", "memory_signature", "other_error"] {
                        counter.add(0, &[("stage", stage.into()), ("outcome", outcome.into())]);
                    }
                }
                counter
            }))
            .ok()
        } else {
            None
        };
        self.telemetry = telemetry;
        self
    }

    /// The state over connected backends: shadow mode (when `shadow` is
    /// given) wraps the cache adapter (under the cache namespace), the
    /// databases and the publisher, then the static data is loaded.
    pub async fn with_backends(
        mut config: Config,
        hooks: Arc<dyn Hooks>,
        shadow: Option<Arc<Shadow>>,
        backends: Backends,
    ) -> Result<Self, BootError> {
        let Backends { cache, abuse, locks, pubsub, queue, pools } = backends;
        crate::runtimes::fill_enabled(&mut config).await?;
        if shadow.is_some() {
            tracing::warn!("shadow mode: serving GET and HEAD, and dry runs of writes, with every write refused");
        }
        let cache = match &shadow {
            Some(shadow) => Arc::new(ReadOnlyCache::new(cache, shadow.clone())),
            None => cache,
        };
        let cache = Arc::new(shared_cache(cache, &config.cache_namespace));
        let publisher = match (hooks.broker(&config).await?, queue) {
            (Some(broker), _) => crate::queue::Publisher::with_broker(broker),
            (None, Some(queue)) => crate::queue::Publisher::new(queue),
            (None, None) => {
                let reason = format!(
                    "{} uses '{}'; the Rust API publishes to Redis queues only",
                    config.redis.queue.source, config.redis.queue.scheme
                );
                tracing::warn!("{reason}: jobs are not published");
                crate::queue::Publisher::unavailable(reason)
            }
        };
        let publisher = publisher.with_shadow(shadow.clone());
        let lock = crate::locking::Locking::new(locks);

        // The email domain lists are embedded in utopia-emails: parse them
        // now rather than on the first request that needs them.
        let _ = utopia_emails::Lists::global();
        let translations = Translations::load(&config.asset(assets::TRANSLATIONS)).await;
        let dictionary = crate::validators::load_dictionary(&config.asset(assets::PASSWORDS));
        let geo = match &config.geo_endpoint {
            Some(endpoint) => Geo::service(endpoint.as_str(), config.geo_secret.clone()),
            None => Geo::embedded(),
        };
        let runtime_stages = crate::runtimes::Stages::load(
            &config.runtime_stages,
            &config.asset(assets::RUNTIME_STAGES),
            &config.runtime_stages_overrides,
        )
        .await?;
        let pwned = Pwned::from_dsn(&config.pwned_dsn, !config.development)?;

        let executions = executions_client(&config.executions_dsn);
        let usage_health = usage_health_client(&config);
        let engines = connection_engines(&pools).await;
        let hostnames =
            if config.connection_hostnames { connection_hostnames(&config.databases) } else { HashMap::new() };

        let edition = hooks.clone();
        let databases = Arc::new(
            Databases::new(
                pools,
                cache.clone(),
                &config.platform_namespace,
                &config.filters_path,
                config.shared_tables.clone(),
                config.statement_timeout,
            )
            .with_hostnames(hostnames)
            .with_engines(engines)
            .with_shadow(shadow.clone())
            .with_platform_hooks(hooks.platform_hooks(&config, &publisher))
            .with_platform_cache_writer_timeout(hooks.platform_cache_writer_timeout())
            .with_project_hooks(hooks.project_hooks(&config))
            .with_project_handle(Box::new(move |project, db| edition.project_handle(project, db)))
            .with_tenant_hooks(hooks.tenant_hooks(&config)),
        );
        // The `encrypt` filter reads project keys from this state's platform database.
        let platform = Arc::downgrade(&databases);
        crate::database::project_keys::read_from(
            &config.platform_namespace,
            Arc::new(move || match platform.upgrade() {
                Some(databases) => databases.platform(Databases::unchecked()),
                None => Err(crate::Error::internal("The platform database is closed.")),
            }),
        );

        let mut projects = ProjectStore::new(&config.region);
        if let Some((_, platform)) = databases.pools().find(|(name, _)| *name == "console") {
            projects = projects.with_pool(platform.pool.clone());
        }

        Ok(Self {
            databases,
            projects,
            cache,
            publisher,
            pubsub,
            lock,
            timelimit: abuse.as_ref().map(|redis| Timelimit::new(redis.clone(), hooks.timelimit_breaker())),
            abuse,
            phone_codes: crate::locale::phones::load(&config.asset(assets::PHONES)).await,
            country_codes: crate::locale::places::load(&config.asset(assets::COUNTRIES)).await,
            eu_codes: crate::locale::places::load_eu(&config.asset(assets::EUROPEAN_UNION)).await,
            continent_codes: crate::locale::places::load(&config.asset(assets::CONTINENTS)).await,
            locale_currencies: crate::locale::catalog::load(&config.asset(assets::CURRENCIES)).await,
            runtime_stages,
            site_frameworks: crate::sites::load_frameworks(&config).await,
            site_templates: crate::sites::load_templates(&config).await,
            compute: crate::compute::Catalogs::load(&config, hooks.as_ref()).await,
            locale_languages: crate::locale::catalog::load(&config.asset(assets::LANGUAGES)).await,
            organization_scopes: crate::console::load(&config.asset(assets::ORGANIZATION_SCOPES)).await,
            avatars: crate::avatars::Catalogs::load(&config).await,
            console_variables: crate::console::variables::Settings::load(&config),
            project_scopes: crate::console::load(&config.asset(assets::PROJECT_SCOPES)).await,
            locale_codes: crate::locale::catalog::load(&config.asset(assets::LOCALES)).await,
            video_codecs: crate::videos::enabled_codecs(&config.asset(assets::VIDEO_CODECS)).await,
            switches: crate::switches::Switches::load(&config, &*hooks).await,
            translations,
            dictionary,
            geo,
            pwned,
            bus: Arc::new(Bus::new(hooks.listeners())),
            hooks,
            certified: std::sync::Mutex::default(),
            shadow,
            shares: crate::share::Shares::with_percent(&NoTelemetry, config.db_project_share_percent),
            readback_readers: Arc::new(utopia_async::sync::Semaphore::new((config.db_pool_size / 2).clamp(1, 32))),
            config,
            telemetry: Arc::new(NoTelemetry),
            http: HttpInstruments::new(&NoTelemetry),
            dry_runs: dry_runs(&NoTelemetry),
            eligible_creates: eligible_creates(&NoTelemetry),
            create_readbacks: create_readbacks(&NoTelemetry),
            transaction_commits: crate::telemetry::TransactionCommits::new(&NoTelemetry),
            commit_events: crate::telemetry::CommitEvents::new(&NoTelemetry),
            dry_run_results: dry_run_results(&NoTelemetry),
            write_results: write_results(&NoTelemetry),
            execution_list_reads: None,
            compute_lists: None,
            unported: unported(&NoTelemetry),
            jobs: crate::jobs::Jobs::default(),
            cleanups: crate::cleanups::Cleanups::default(),
            fallback: fallback(&NoTelemetry),
            profiler: None,
            runtime_delay: None,
            cache_connections: None,
            cache_health: None,
            executions,
            usage_health,
        })
    }

    /// `PUBLISH <channel> <message>` on the pub/sub connection; nothing
    /// with a `none://` one (PHP's `PubSub\Adapter\None`), and nothing but
    /// a counted refusal in shadow mode.
    pub async fn publish(&self, channel: &str, message: &[u8]) -> utopia_cache::redis::RedisResult<()> {
        if self.is_shadow()
            && let Some(run) = crate::shadow::dry_run()
        {
            run.published(channel, message);
            return Ok(());
        }
        if self.refuse_in_shadow(Blocked::Publish, channel) {
            return Ok(());
        }
        let Some(mut pubsub) = self.pubsub.clone() else { return Ok(()) };
        utopia_cache::redis::cmd("PUBLISH").arg(channel).arg(message).query_async::<i64>(&mut pubsub).await.map(drop)
    }

    /// Publishes a console user's own event to their realtime connections, now.
    pub async fn console_event<T: serde::Serialize>(
        &self,
        pattern: &str,
        params: &[(String, String)],
        user_id: &str,
        payload: &T,
    ) {
        let Ok(events) = crate::event::generate_events(pattern, params) else { return };
        let Some(target) = crate::event::realtime_target(pattern, params, None) else { return };
        let Ok(payload) = serde_json::to_string(payload).and_then(|json| crate::event::Text::new(&json)) else {
            return;
        };
        let Some(message) = crate::event::realtime_message(
            crate::database::Project::CONSOLE,
            &target,
            Some(user_id),
            &events,
            &payload,
        ) else {
            return;
        };
        if let Err(e) = self.publish("realtime", &message).await {
            tracing::warn!(error = %e, "realtime publish failed");
        }
    }

    /// A connection of its own to the pub/sub server, for a process that subscribes. None with
    /// a `none://` server, which publishes nothing.
    pub async fn subscriber(&self) -> Option<utopia_cache::redis::RedisResult<utopia_cache::redis::aio::PubSub>> {
        let server = unless_none(&self.config.redis.pubsub)?;
        Some(match redis_client(&server.url()) {
            Ok(client) => client.get_async_pubsub().await,
            Err(error) => Err(error),
        })
    }

    /// The platform's hostnames: the edition's ([`crate::platform::Hooks::platform_hostnames`]), else CE's.
    pub fn platform_hostnames(&self) -> Vec<String> {
        self.hooks.platform_hostnames().unwrap_or_else(|| self.config.platform_hostnames())
    }

    /// Whether this process runs in shadow mode.
    pub fn is_shadow(&self) -> bool {
        self.shadow.is_some()
    }

    /// In shadow mode, counts and logs the side effect `what` as refused and
    /// returns `true`: the caller skips it.
    pub fn refuse_in_shadow(&self, kind: Blocked, what: &str) -> bool {
        match &self.shadow {
            Some(shadow) => {
                shadow.block(kind, what);
                true
            }
            None => false,
        }
    }
}

fn eligible_creates(telemetry: &dyn Telemetry) -> Counter {
    telemetry.counter("databases.creates.eligible", Some("{write}"), None)
}

fn create_readbacks(telemetry: &dyn Telemetry) -> Counter {
    telemetry.counter("databases.creates.readback", Some("{write}"), None)
}

fn dry_runs(telemetry: &dyn Telemetry) -> Counter {
    telemetry.counter("shadow.dry_runs", Some("{request}"), None)
}

fn dry_run_results(telemetry: &dyn Telemetry) -> Counter {
    telemetry.counter("shadow.dry_run.results", Some("{request}"), None)
}

fn write_results(telemetry: &dyn Telemetry) -> Counter {
    telemetry.counter("rust.writes.results", Some("{request}"), None)
}

fn unported(telemetry: &dyn Telemetry) -> Counter {
    telemetry.counter("unported.requests", Some("{request}"), None)
}

fn fallback(telemetry: &dyn Telemetry) -> Counter {
    telemetry.counter("fallback.requests", Some("{request}"), None)
}

/// The cache adapter shared with PHP over `connection`. Both runtimes read and
/// write MessagePack; an entry that does not decode is a miss. Rust-only
/// entries use the native codec (`Cache::save_native`).
fn redis_cache<C>(connection: C, grace_ms: i64) -> Arc<dyn utopia_cache::DynAdapter>
where
    C: utopia_cache::redis::aio::ConnectionLike + Clone + Send + Sync + 'static,
{
    let adapter = utopia_cache::Redis::new(connection).with_lease_grace_window(grace_ms);
    // Shared and dedicated adapters can use the same connections but have
    // independent failure windows. Only dedicated adapters have a grace period.
    let key = if grace_ms > 0 { "dedicated-cache" } else { "cache" };
    Arc::new(adapter.with_circuit_breaker(key))
}

/// Dedicated databases can serve point reads from replicas. Reuse the cache
/// connection pool without delaying refills on the shared database servers.
fn dedicated_cache<C>(connection: C, config: &Config) -> Option<Arc<Cache>>
where
    C: utopia_cache::redis::aio::ConnectionLike + Clone + Send + Sync + 'static,
{
    let ms = config.dedicated_cache_lease_grace_ms;
    (ms > 0).then(|| Arc::new(shared_cache(redis_cache(connection, ms), &config.cache_namespace)))
}

/// The cache over `adapter`. A `namespace` prefixes every key, PHP's and
/// Rust's own, as `$cache->withNamespace()` does.
fn shared_cache(adapter: Arc<dyn utopia_cache::DynAdapter>, namespace: &str) -> Cache {
    let cache = Cache::from_dyn(adapter);
    if namespace.is_empty() { cache } else { cache.with_namespace(namespace) }
}

/// The Redis connection of each concern; `None` for one that is `none://`.
struct RedisConnections {
    /// Several connections, each command on the next ([`utopia_cache::RoundRobin`]).
    cache: Option<utopia_cache::RoundRobin<ConnectionManager>>,
    abuse: Option<ConnectionManager>,
    locks: ConnectionManager,
    pubsub: Option<ConnectionManager>,
    /// `None` when the queues are on a broker other than Redis.
    queue: Option<ConnectionManager>,
}

impl RedisConnections {
    /// Connects to each server with TCP_NODELAY, as phpredis does. The
    /// cache's server gets `count` multiplexed connections and the cache
    /// spreads its commands over them ([`utopia_cache::RoundRobin`]), so a
    /// slow one slows only its share. Pub/sub and the queues share a
    /// connection of their own, also on the cache's server (one server,
    /// `_APP_REDIS_*`, holds every concern unless Cloud's connection variables
    /// split them); the locks and the abuse limits get one each
    /// ([`short_wait_connection`]).
    ///
    /// The cache, the abuse limits and pub/sub may be `none://`, as in PHP:
    /// no connection is opened for them.
    async fn open(servers: &RedisServers, count: usize) -> Result<Self, BootError> {
        for dsn in [&servers.cache, &servers.abuse, &servers.pubsub] {
            if !dsn.is_none() {
                redis_scheme(dsn)?;
            }
        }
        redis_scheme(&servers.locks)?;
        if servers.queue.scheme.is_empty() {
            redis_scheme(&servers.queue)?;
        }
        let queue = servers.queue.is_redis().then_some(&servers.queue);
        let cache = unless_none(&servers.cache).map(RedisDsn::url);
        let others: Vec<String> =
            [unless_none(&servers.pubsub), queue].into_iter().flatten().map(RedisDsn::url).collect();

        let mut opened: HashMap<String, Vec<ConnectionManager>> = HashMap::new();
        for url in cache.iter().chain(&others) {
            if opened.contains_key(url) {
                continue;
            }
            let ours = if cache.as_ref() == Some(url) { count.max(1) } else { 0 };
            let theirs = usize::from(others.contains(url));
            let client = redis_client(url)?;
            let mut connections = Vec::new();
            for _ in 0..ours + theirs {
                connections.push(ConnectionManager::new(client.clone()).await?);
            }
            opened.insert(url.clone(), connections);
        }
        let other = |dsn: &RedisDsn| opened[&dsn.url()].last().expect("a connection for each server").clone();
        let cache = cache.map(|url| {
            let connections = &opened[&url];
            let theirs = usize::from(others.contains(&url));
            utopia_cache::RoundRobin::new(connections[..connections.len() - theirs].to_vec())
        });
        Ok(Self {
            cache,
            abuse: unless_none(&servers.abuse).map(short_wait_connection).transpose()?,
            locks: short_wait_connection(&servers.locks)?,
            pubsub: unless_none(&servers.pubsub).map(other),
            queue: queue.map(other),
        })
    }
}

/// The connection of a concern whose request goes on, or fails, without its server: the abuse
/// limits and the locks. The first command opens it. It waits as long as PHP's settings say for
/// a connection and for a reply, and a lost connection gets one attempt per command, not the
/// manager's default of seven with growing pauses, which every request in between waits for.
fn short_wait_connection(dsn: &RedisDsn) -> utopia_cache::redis::RedisResult<ConnectionManager> {
    let config = ConnectionManagerConfig::new()
        .set_connection_timeout(dsn.connect_timeout)
        .set_response_timeout(dsn.read_timeout)
        .set_number_of_retries(0);
    ConnectionManager::new_lazy_with_config(redis_client(&dsn.url())?, config)
}

/// A client for `url` whose connections set TCP_NODELAY: redis-rs leaves
/// Nagle's algorithm on, which can hold a small command back for up to a
/// round trip while an earlier reply is outstanding on the same socket.
fn redis_client(url: &str) -> utopia_cache::redis::RedisResult<utopia_cache::redis::Client> {
    use utopia_cache::redis::IntoConnectionInfo;
    use utopia_cache::redis::io::tcp::{TcpSettings, socket2::TcpKeepalive};
    utopia_cache::redis::Client::open(url.into_connection_info()?.set_tcp_settings(
        TcpSettings::default().set_nodelay(true).set_keepalive(TcpKeepalive::new().with_time(Duration::from_secs(30))),
    ))
}

/// `dsn` unless it is `none://`.
fn unless_none(dsn: &RedisDsn) -> Option<&RedisDsn> {
    (!dsn.is_none()).then_some(dsn)
}

/// Fails unless `dsn` is a Redis server this process can connect to.
fn redis_scheme(dsn: &RedisDsn) -> Result<(), BootError> {
    match dsn.scheme.as_str() {
        _ if dsn.is_redis() => Ok(()),
        "" => Err(format!("{} is not a valid DSN", dsn.source).into()),
        scheme => {
            Err(format!("{} uses '{scheme}'; the Rust API supports redis and redis-multiplexing", dsn.source).into())
        }
    }
}

/// The adapter a database DSN's scheme opens, as `app/init/registers.php` picks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    /// `mariadb` and `mysql` (MariaDB's adapter with MySQL's differences) and `postgresql`.
    Sql(Engine),
    /// `mongodb`: `Utopia\Database\Adapter\Mongo` over `Utopia\Mongo\Client`.
    Mongo,
}

/// The SQL engine of a database DSN's scheme: `mariadb`, `mysql` and `postgresql`.
fn engine_of(scheme: &str) -> Option<Engine> {
    match scheme {
        "mariadb" => Some(Engine::MariaDb),
        "mysql" => Some(Engine::MySql),
        "postgresql" | "postgres" => Some(Engine::Postgres),
        _ => None,
    }
}

/// The adapter of a database DSN's scheme: a SQL engine ([`engine_of`]) or `mongodb`.
fn backend_of(scheme: &str) -> Option<Backend> {
    match scheme {
        "mongodb" => Some(Backend::Mongo),
        _ => engine_of(scheme).map(Backend::Sql),
    }
}

/// The client settings a `mongodb` pool connects with, as `app/init/registers.php` builds
/// `new Client($dsnDatabase, $dsnHost, $dsnPort, $dsnUser, $dsnPass, false)`: no TLS.
fn mongo_config(dsn: &DatabaseDsn) -> utopia_mongo::Config {
    utopia_mongo::Config::new(&dsn.database, &dsn.host, i64::from(dsn.port), &dsn.user, &dsn.password)
}

/// One adapter of a pool: a SQL connection, or a connected MongoDB client.
async fn open(
    backend: Backend,
    sql: Option<DriverConfig>,
    mongo: Option<utopia_mongo::Config>,
) -> utopia_database::Result<Pooled> {
    match backend {
        Backend::Sql(engine) => {
            let config = sql.expect("a SQL pool has driver settings");
            Ok(Pooled::new(Sql::connect(engine, config).await?))
        }
        Backend::Mongo => {
            let config = mongo.expect("a MongoDB pool has client settings");
            let client = utopia_mongo::Client::new(config).map_err(utopia_database::adapter::mongo::from_client)?;
            client.connect().await.map_err(utopia_database::adapter::mongo::from_client)?;
            Ok(Pooled::new(Mongo::new(Arc::new(client)).await?))
        }
    }
}

/// How a database pool's connections reach `dsn`: the server, credentials and database
/// `app/init/registers.php` opens its PDO connections with (utf8mb4 on MariaDB and MySQL, a
/// 3-second connect timeout), as the drivers' own config.
fn driver_config(dsn: &DatabaseDsn, engine: Engine) -> DriverConfig {
    let config = match engine {
        Engine::MariaDb | Engine::MySql => DriverConfig::mysql(&dsn.host, dsn.port),
        _ => DriverConfig::postgres(&dsn.host, dsn.port),
    };
    config.user(&dsn.user).password(&dsn.password).database(&dsn.database)
}

/// A pool named `name` of `size` connections to `dsn`, as `app/init/registers.php` builds a
/// `database` pool: the engine's adapter over [`driver_config`], on the DSN's
/// database, waiting up to 10 seconds for a connection (`_APP_CONNECTIONS_TIMEOUT`'s default)
/// unless the pool is stuck ([`utopia_pools::Pool::fail_fast`]). It opens no connection yet.
fn lazy(
    dsn: &DatabaseDsn,
    name: &str,
    backend: Backend,
    size: usize,
    telemetry: &dyn Telemetry,
) -> Result<Connections, BootError> {
    let sql = match backend {
        Backend::Sql(engine) => Some(driver_config(dsn, engine)),
        Backend::Mongo => None,
    };
    let mongo = (backend == Backend::Mongo).then(|| mongo_config(dsn));
    let database = dsn.database.clone();
    let pool = utopia_pools::Pool::with_telemetry(
        utopia_pools::Channel::new(),
        name,
        size.max(1),
        move || {
            let (sql, mongo, database) = (sql.clone(), mongo.clone(), database.clone());
            async move {
                let adapter = open(backend, sql, mongo).await?;
                adapter.0.set_database(&database);
                Ok::<_, utopia_database::Error>(adapter)
            }
        },
        10.0,
        telemetry,
    )?;
    pool.fail_fast();
    Ok(Connections { pool })
}

/// [`lazy`], open before the server listens. Waits up to 30 seconds for the server, answers ahead
/// what every connection answers alike ([`Pool::warm`]), then opens the rest of the pool ([`fill`]).
async fn connect(
    dsn: &DatabaseDsn,
    name: &str,
    backend: Backend,
    size: usize,
    telemetry: &dyn Telemetry,
) -> Result<Connections, BootError> {
    let Connections { pool } = lazy(dsn, name, backend, size, telemetry)?;
    let mut attempt = 0;
    loop {
        match Pool::new(pool.clone()).warm().await {
            Ok(()) => break,
            Err(e) if attempt < 30 => {
                tracing::warn!(error = %e, database = dsn.name, "waiting for the database");
                attempt += 1;
                utopia_async::sleep(Duration::from_secs(1)).await;
            }
            Err(e) => return Err(e.into()),
        }
    }
    let opened = fill(&pool).await;
    tracing::info!(database = dsn.name, opened, size = pool.size(), "database pool opened");
    Ok(Connections { pool })
}

/// Opens every connection `pool` may hold, all at once, and leaves them
/// idle; returns how many are idle. Opening a connection takes a few round
/// trips (TCP, TLS, the handshake), and across regions each is tens of
/// milliseconds: without this, the first requests on a new process pay them.
/// A connection that fails to open is left for the first request that needs
/// it, as before.
async fn fill<T, A>(pool: &utopia_pools::Pool<T, A>) -> usize
where
    T: utopia_pools::Resource,
    A: utopia_pools::Adapter<T>,
{
    let taken = futures_util::future::join_all((0..pool.size()).map(|_| pool.pop())).await;
    let mut opened = 0;
    for connection in taken {
        match connection {
            Ok(connection) => {
                pool.reclaim(&connection);
                opened += 1;
            }
            Err(e) => tracing::warn!(error = %e, pool = pool.name(), "could not open a pooled connection"),
        }
    }
    opened
}

/// The host of each pool's DSN, by pool: `console` for the first database,
/// `database_<name>` for each.
fn connection_hostnames(databases: &[crate::config::DatabaseDsn]) -> HashMap<String, String> {
    let mut hostnames = HashMap::new();
    if let Some(console) = databases.first() {
        hostnames.insert("console".to_owned(), console.host.clone());
    }
    for dsn in databases {
        hostnames.insert(format!("database_{}", dsn.name), dsn.host.clone());
    }
    hostnames
}

/// The engine of each pool, as a connection of it says: the adapter the pool was opened with,
/// not a second reading of its DSN. A pool that gives no connection, or one that is not SQL,
/// has none.
async fn connection_engines(pools: &HashMap<String, Connections>) -> HashMap<String, Engine> {
    let mut engines = HashMap::new();
    for (name, connections) in pools {
        let Ok(connection) = connections.pool.pop().await else { continue };
        if let Some(sql) = connection.resource().0.as_any().downcast_ref::<Sql>() {
            engines.insert(name.clone(), sql.engine());
        }
        connections.pool.reclaim(&connection);
    }
    let mut named: Vec<String> = engines.iter().map(|(pool, engine)| format!("{pool}={engine:?}")).collect();
    named.sort();
    tracing::info!(engines = %named.join(","), unread = pools.len() - engines.len(), "database pool engines");
    engines
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU8, Ordering};

    fn dsn(scheme: &str, port: u16) -> DatabaseDsn {
        DatabaseDsn {
            name: "db_main".to_owned(),
            scheme: scheme.to_owned(),
            host: "db".to_owned(),
            port,
            user: "user".to_owned(),
            password: "password".to_owned(),
            database: "appwrite".to_owned(),
        }
    }

    #[test]
    fn each_pool_reports_the_host_of_its_dsn() {
        let mut console = dsn("mysql", 3306);
        console.name = "db_console".to_owned();
        console.host = "proxysql-console".to_owned();
        let hostnames = connection_hostnames(&[console, dsn("mysql", 3306)]);
        assert_eq!(hostnames["console"], "proxysql-console");
        assert_eq!(hostnames["database_db_console"], "proxysql-console");
        assert_eq!(hostnames["database_db_main"], "db");
        assert_eq!(hostnames.len(), 3);
        assert!(connection_hostnames(&[]).is_empty());
    }

    fn redis(source: &str, scheme: &str) -> RedisDsn {
        RedisDsn {
            source: source.to_owned(),
            scheme: scheme.to_owned(),
            host: "cache".to_owned(),
            port: 6379,
            user: None,
            password: None,
            connect_timeout: Some(Duration::from_secs(3)),
            read_timeout: Some(Duration::from_secs(3)),
        }
    }

    /// A Redis server of hashes, in memory: `HGET`, and `HMSET` of one field.
    #[derive(Clone, Default)]
    struct Hashes(Arc<std::sync::Mutex<HashMap<Field, Vec<u8>>>>);

    /// A hash's key and field.
    type Field = (Vec<u8>, Vec<u8>);

    impl utopia_cache::redis::aio::ConnectionLike for Hashes {
        fn req_packed_command<'a>(
            &'a mut self,
            cmd: &'a utopia_cache::redis::Cmd,
        ) -> utopia_cache::redis::RedisFuture<'a, utopia_cache::redis::Value> {
            use utopia_cache::redis::{Arg, Value};
            let args: Vec<Vec<u8>> = cmd
                .args_iter()
                .filter_map(|a| match a {
                    Arg::Simple(a) => Some(a.to_vec()),
                    _ => None,
                })
                .collect();
            let mut hashes = self.0.lock().unwrap();
            let reply = match args.first().map(Vec::as_slice) {
                Some(b"HGET") => {
                    hashes.get(&(args[1].clone(), args[2].clone())).map_or(Value::Nil, |v| Value::BulkString(v.clone()))
                }
                Some(b"HMSET") => {
                    hashes.insert((args[1].clone(), args[2].clone()), args[3].clone());
                    Value::Okay
                }
                _ => Value::Nil,
            };
            Box::pin(async move { Ok(reply) })
        }

        fn req_packed_commands<'a>(
            &'a mut self,
            _: &'a utopia_cache::redis::Pipeline,
            _: usize,
            _: usize,
        ) -> utopia_cache::redis::RedisFuture<'a, Vec<utopia_cache::redis::Value>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn get_db(&self) -> i64 {
            0
        }
    }

    impl Hashes {
        fn set(&self, key: &str, field: &str, value: &[u8]) {
            self.0.lock().unwrap().insert((key.into(), field.into()), value.to_vec());
        }

        fn get(&self, key: &str, field: &str) -> Option<Vec<u8>> {
            self.0.lock().unwrap().get(&(key.as_bytes().to_vec(), field.as_bytes().to_vec())).cloned()
        }
    }

    /// UTOPIA_CACHE_REDIS names an isolated test Redis. The peer runs PHP's
    /// versioned scripts with a one-second window, independently of our builder.
    #[utopia_async::test]
    async fn lease_grace_applies_to_both_purge_and_refill() {
        use php_std::Value;
        use utopia_cache::{Redis, redis};

        let Ok(url) = std::env::var("UTOPIA_CACHE_REDIS") else { return };
        let mut connection = redis::Client::open(url).unwrap().get_connection_manager().await.unwrap();
        let mut config = Config::from_env();
        config.cache_namespace = "v2:".into();
        let peer = shared_cache(
            Arc::new(Redis::new(connection.clone()).with_lease_grace_window(1000)),
            &config.cache_namespace,
        );
        assert_eq!(config.dedicated_cache_lease_grace_ms, 0);
        assert!(dedicated_cache(connection.clone(), &config).is_none());
        config.dedicated_cache_lease_grace_ms = 1000;
        let guarded = dedicated_cache(connection.clone(), &config).unwrap();
        let default = shared_cache(redis_cache(connection.clone(), 0), &config.cache_namespace);
        let mut pending = Vec::new();
        for (api, accepts_old) in [(&default, true), (guarded.as_ref(), false)] {
            for (clear, refill, php_purge) in [(&peer, api, true), (api, &peer, false)] {
                for slot in ["movies:m1", "_metadata:movies"] {
                    let key = format!("grace:{}:collection:{slot}", utopia_cache::versioned::fresh());
                    assert!(clear.save(&key, &Value::from("before"), "row", 60).await.unwrap());
                    if php_purge {
                        // PHP stamps the same deadline but leaves the hash without a TTL.
                        let removed = redis::cmd("EVAL")
                            .arg(utopia_cache::versioned::LUA_PURGE)
                            .arg(1)
                            .arg(format!("v2:{key}"))
                            .arg("")
                            .arg(1000)
                            .query_async::<i64>(&mut connection)
                            .await
                            .unwrap();
                        assert_eq!(removed, 1);
                    } else {
                        assert!(clear.purge(&key, "").await.unwrap());
                    }
                    let ttl =
                        redis::cmd("PTTL").arg(format!("v2:{key}")).query_async::<i64>(&mut connection).await.unwrap();
                    if php_purge {
                        assert_eq!(ttl, -1);
                    } else if accepts_old {
                        assert_eq!(ttl, -2);
                    } else {
                        assert!((1..=1000).contains(&ttl));
                    }
                    assert_eq!(refill.refill_blocked(&key).await.unwrap(), !accepts_old);
                    let lease = refill.lease(&key).await.unwrap();
                    let old = Value::from("old");
                    assert_eq!(refill.save_with_lease(&key, &old, "row", &lease).await.unwrap(), accepts_old);
                    assert_eq!(clear.load(&key, 60, "row").await.unwrap(), accepts_old.then_some(old));
                    if accepts_old {
                        redis::cmd("DEL").arg(format!("v2:{key}")).query_async::<()>(&mut connection).await.unwrap();
                    } else {
                        pending.push((key, refill));
                    }
                }
            }
        }
        utopia_async::sleep(Duration::from_millis(1050)).await;
        for (key, refill) in pending {
            assert!(!refill.refill_blocked(&key).await.unwrap());
            let lease = refill.lease(&key).await.unwrap();
            let fresh = Value::from("fresh");
            assert!(refill.save_with_lease(&key, &fresh, "row", &lease).await.unwrap());
            assert_eq!(refill.load(&key, 60, "row").await.unwrap(), Some(fresh));
            redis::cmd("DEL").arg(format!("v2:{key}")).query_async::<()>(&mut connection).await.unwrap();
        }
    }

    /// Shared entries are MessagePack; one in another format is a miss, not an
    /// error.
    #[utopia_async::test]
    async fn entries_in_another_format_are_misses() {
        use utopia_cache::Codec;
        let redis = Hashes::default();
        let cache = shared_cache(redis_cache(redis.clone(), 0), "");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        redis.set("users:u1", "h", format!(r#"{{"time":{now},"data":"json"}}"#).as_bytes());
        assert_eq!(cache.load("users:u1", 60, "h").await.unwrap(), None);
        let msgpack = utopia_cache::MessagePack.encode_envelope(now as i64, &php_std::Value::from("msgpack")).unwrap();
        redis.set("users:u1", "h", &msgpack);
        assert_eq!(cache.load("users:u1", 60, "h").await.unwrap(), Some(php_std::Value::from("msgpack")));

        let value = php_std::Value::from("saved");
        assert!(cache.save("users:u1", &value, "h", 0).await.unwrap());
        assert_eq!(&redis.get("users:u1", "h").unwrap()[..2], utopia_cache::MessagePack::MARKER);
        assert_eq!(cache.load("users:u1", 60, "h").await.unwrap(), Some(value));
    }

    /// `_APP_CACHE_NAMESPACE` prefixes the Redis keys as PHP's `withNamespace()` does.
    #[utopia_async::test]
    async fn the_cache_namespace_prefixes_redis_keys() {
        let redis = Hashes::default();
        let value = php_std::Value::from("x");
        assert!(
            shared_cache(redis_cache(redis.clone(), 0), "v2:")
                .save("Default-Cache-Console:k", &value, "h", 0)
                .await
                .unwrap()
        );
        assert!(redis.get("v2:default-cache-console:k", "h").is_some());
        assert!(shared_cache(redis_cache(redis.clone(), 0), "").save("k", &value, "h", 0).await.unwrap());
        assert!(redis.get("k", "h").is_some());
    }

    #[test]
    fn only_redis_servers_boot() {
        assert!(redis_scheme(&redis("_APP_REDIS_HOST", "redis")).is_ok());
        assert!(redis_scheme(&redis("_APP_CONNECTIONS_CACHE", "redis-multiplexing")).is_ok());
        assert_eq!(
            redis_scheme(&redis("_APP_CONNECTIONS_CACHE", "redis-cluster")).unwrap_err().to_string(),
            "_APP_CONNECTIONS_CACHE uses 'redis-cluster'; the Rust API supports redis and redis-multiplexing"
        );
        assert_eq!(
            redis_scheme(&redis("_APP_CONNECTIONS_LOCKS", "")).unwrap_err().to_string(),
            "_APP_CONNECTIONS_LOCKS is not a valid DSN"
        );
    }

    /// The cache, the abuse limits and pub/sub may be `none://`, as PHP's
    /// `app/init/registers.php` allows; the locks may not.
    #[utopia_async::test]
    async fn none_turns_off_the_cache_abuse_and_pubsub_but_not_the_locks() {
        let none = |source: &str| redis(source, "none");
        let servers = |locks: RedisDsn| RedisServers {
            cache: none("_APP_CONNECTIONS_CACHE"),
            abuse: none("_APP_CONNECTIONS_TIMELIMIT"),
            locks,
            pubsub: none("_APP_CONNECTIONS_PUBSUB"),
            queue: redis("_APP_CONNECTIONS_QUEUE", "nats"),
        };
        let Err(e) = RedisConnections::open(&servers(none("_APP_CONNECTIONS_LOCKS")), 1).await else {
            panic!("locks on none://");
        };
        assert_eq!(
            e.to_string(),
            "_APP_CONNECTIONS_LOCKS uses 'none'; the Rust API supports redis and redis-multiplexing"
        );
    }

    /// Commands a fake Redis received: the connection (by the order it was
    /// accepted) and the command's name.
    type Received = Arc<std::sync::Mutex<Vec<(usize, String)>>>;

    /// A Redis that answers `PING` with `PONG` (`HGET` misses, `PUBLISH`
    /// reaches no one) and records which connection sent it. Returns its port.
    fn tagging_redis(received: Received) -> u16 {
        tagging_redis_with_ping(received, b"+PONG\r\n")
    }

    fn tagging_redis_with_ping(received: Received, ping_reply: &'static [u8]) -> u16 {
        tagging_redis_on(std::net::TcpListener::bind("127.0.0.1:0").unwrap(), received, ping_reply, None)
    }

    fn tagging_redis_on(
        listener: std::net::TcpListener,
        received: Received,
        ping_reply: &'static [u8],
        fault: Option<Arc<AtomicU8>>,
    ) -> u16 {
        use std::io::{BufRead, BufReader, Read, Write};
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().flatten().enumerate() {
                let received = received.clone();
                let fault = fault.clone();
                if let Some(fault) = &fault {
                    received.lock().unwrap().push((n, "CONNECT".to_owned()));
                    if n >= 3 && fault.load(Ordering::Relaxed) == 2 {
                        socket2::Socket::from(stream).set_linger(Some(Duration::ZERO)).unwrap();
                        continue;
                    }
                }
                std::thread::spawn(move || {
                    let mut writer = stream.try_clone().unwrap();
                    let mut reader = BufReader::new(stream);
                    let mut line = String::new();
                    loop {
                        line.clear();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        let Some(Ok(count)) = line.trim_end().strip_prefix('*').map(str::parse::<usize>) else {
                            return;
                        };
                        let mut name = String::new();
                        for i in 0..count {
                            line.clear();
                            reader.read_line(&mut line).unwrap();
                            let length: usize = line.trim_end().trim_start_matches('$').parse().unwrap();
                            let mut arg = vec![0; length + 2];
                            reader.read_exact(&mut arg).unwrap();
                            if i == 0 {
                                name = String::from_utf8_lossy(&arg[..length]).to_uppercase();
                            }
                        }
                        let reply: &[u8] = match name.as_str() {
                            "PING" => ping_reply,
                            "HGET" => b"$-1\r\n",
                            "PUBLISH" => b":0\r\n",
                            _ => b"+OK\r\n",
                        };
                        received.lock().unwrap().push((n, name));
                        if let Some(fault) = &fault {
                            let fault = fault.load(Ordering::Relaxed);
                            if n == 0 && fault != 0 {
                                continue;
                            }
                            if n == 2 && fault == 2 {
                                return;
                            }
                        }
                        if writer.write_all(reply).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        port
    }

    fn local(source: &str, port: u16) -> RedisDsn {
        RedisDsn { host: "127.0.0.1".to_owned(), port, ..redis(source, "redis") }
    }

    /// The connections that received `command`, in order.
    fn senders(received: &Received, command: &str) -> Vec<usize> {
        received.lock().unwrap().iter().filter(|(_, name)| name == command).map(|(n, _)| *n).collect()
    }

    /// A cache on a server of its own opens `count` connections and sends
    /// each command on the next; the locks' server gets one.
    #[utopia_async::test]
    async fn the_cache_spreads_over_count_connections() {
        let (cache, locks) = (Received::default(), Received::default());
        let none = |source: &str| redis(source, "none");
        let servers = RedisServers {
            cache: local("_APP_CONNECTIONS_CACHE", tagging_redis(cache.clone())),
            abuse: none("_APP_CONNECTIONS_TIMELIMIT"),
            locks: local("_APP_CONNECTIONS_LOCKS", tagging_redis(locks.clone())),
            pubsub: none("_APP_CONNECTIONS_PUBSUB"),
            queue: redis("_APP_CONNECTIONS_QUEUE", "nats"),
        };
        let redis = RedisConnections::open(&servers, 4).await.unwrap();
        let adapter = shared_cache(redis_cache(redis.cache.unwrap(), 0), "");
        for i in 0..8 {
            assert_eq!(adapter.load(&format!("k{i}"), 60, "").await.unwrap(), None);
        }
        let mut sent = senders(&cache, "HGET");
        sent.sort_unstable();
        assert_eq!(sent.len(), 8);
        let used: HashSet<usize> = sent.iter().copied().collect();
        assert_eq!(used.len(), 4, "every connection takes its share: {sent:?}");
        assert_eq!(sent.iter().filter(|n| **n == sent[0]).count(), 2);
        drop(redis.locks);
        let opened: HashSet<usize> = locks.lock().unwrap().iter().map(|(n, _)| *n).collect();
        assert!(opened.len() <= 1, "the locks open one connection: {opened:?}");
    }

    /// On a server shared with pub/sub, pub/sub gets a connection besides
    /// the cache's `count`: a `PUBLISH` never waits behind a cache command.
    #[utopia_async::test]
    async fn the_cache_leaves_pubsub_its_own_connection() {
        let received = Received::default();
        let port = tagging_redis(received.clone());
        let servers = RedisServers {
            cache: local("_APP_CONNECTIONS_CACHE", port),
            abuse: local("_APP_CONNECTIONS_TIMELIMIT", port),
            locks: local("_APP_CONNECTIONS_LOCKS", port),
            pubsub: local("_APP_CONNECTIONS_PUBSUB", port),
            queue: redis("_APP_CONNECTIONS_QUEUE", "nats"),
        };
        let redis = RedisConnections::open(&servers, 3).await.unwrap();
        let adapter = shared_cache(redis_cache(redis.cache.unwrap(), 0), "");
        for i in 0..6 {
            assert_eq!(adapter.load(&format!("k{i}"), 60, "").await.unwrap(), None);
        }
        let before = senders(&received, "PING");
        check_pubsub_health(None).await.unwrap();
        assert_eq!(senders(&received, "PING"), before);
        check_pubsub_health(redis.pubsub.clone()).await.unwrap();
        assert!(senders(&received, "PUBLISH").is_empty());
        let mut pubsub = redis.pubsub.unwrap();
        utopia_cache::redis::cmd("PUBLISH").arg("realtime").arg("m").query_async::<i64>(&mut pubsub).await.unwrap();
        let publisher = senders(&received, "PUBLISH");
        assert_eq!(publisher.len(), 1);
        assert_eq!(&senders(&received, "PING")[before.len()..], publisher.as_slice());
        let cache: HashSet<usize> = senders(&received, "HGET").into_iter().collect();
        assert_eq!(cache.len(), 3, "the cache's three connections: {cache:?}");
        assert!(!cache.contains(&publisher[0]), "the cache stays off pub/sub's connection");

        // An empty reply leaves the socket open without answering PING.
        for reply in [b"+UNEXPECTED\r\n".as_slice(), b"-ERR private adapter detail\r\n", b""] {
            let failed = Received::default();
            let port = tagging_redis_with_ping(failed.clone(), reply);
            let client = redis_client(&local("_APP_CONNECTIONS_PUBSUB", port).url()).unwrap();
            let connection = ConnectionManager::new(client).await.unwrap();
            // Half a second of slack over the three-second limit, so a longer limit fails here.
            let error = utopia_async::timeout(Duration::from_millis(3500), check_pubsub_health(Some(connection)))
                .await
                .expect("PubSub health must finish within three seconds even when Redis does not reply")
                .unwrap_err();
            assert_eq!(error.status(), 500);
            assert_eq!(error.message, "Pubsub failure on: pubsub");
            assert_eq!(error.public_message(), "Server Error");
            assert!(!senders(&failed, "PING").is_empty());
            assert!(senders(&failed, "PUBLISH").is_empty());
        }
    }

    /// The cache's connection and the spare are timed together, under their own labels, and the
    /// cache's commands stay off the spare.
    #[utopia_async::test]
    async fn the_cache_s_connection_is_timed_next_to_a_spare() {
        use utopia_cache::redis::cmd;

        let received = Received::default();
        let fault = Arc::new(AtomicU8::new(0));
        let port = tagging_redis_on(
            std::net::TcpListener::bind("127.0.0.1:0").unwrap(),
            received.clone(),
            b"+PONG\r\n",
            Some(fault.clone()),
        );
        let client = redis_client(&local("_APP_CONNECTIONS_CACHE", port).url()).unwrap();
        let manager = ConnectionManager::new(client.clone()).await.unwrap();
        let serving = crate::cache_health::ServingConnection::new(manager, client.clone());
        let telemetry = Arc::new(utopia_telemetry::MemoryTelemetry::new());
        let (mut cache, health) = crate::telemetry::CountedConnection::pool(
            std::slice::from_ref(&serving),
            "127.0.0.1",
            port,
            telemetry.clone(),
        );
        let every = Duration::from_millis(20);
        let timed = crate::telemetry::CacheConnections::every(every, &*telemetry, serving.clone(), client);
        let sampled = || {
            let points =
                telemetry.points(utopia_telemetry::Kind::Histogram, "cache.connection.ping").unwrap_or_default();
            ["serving", "spare"].iter().all(|connection| {
                points.iter().any(|point| format!("{point:?}").contains(&format!("\"{connection}\"")))
            })
        };
        utopia_async::timeout(Duration::from_secs(2), async {
            while !sampled() {
                utopia_async::sleep(every).await;
            }
        })
        .await
        .unwrap();
        let sent: HashSet<usize> = senders(&received, "PING").into_iter().collect();
        assert_eq!(sent.len(), 2, "one connection each: {sent:?}");

        // The first socket accepts SET and stays connected without answering.
        fault.store(1, Ordering::Relaxed);
        assert!(cmd("SET").arg("first").arg("v").exec_async(&mut cache).await.unwrap_err().is_timeout());
        utopia_async::timeout(Duration::from_secs(8), async {
            while health.before_update().await {
                utopia_async::sleep(every).await;
            }
        })
        .await
        .unwrap();

        cmd("SET").arg("next").arg("v").exec_async(&mut cache).await.unwrap();
        assert_eq!(senders(&received, "SET"), [0, 2], "each mutation was sent once");
        assert!(senders(&received, "PING").contains(&2), "recovery probed the replacement");
        assert!(serving.replace().await.is_err(), "a second replacement waits for the cooldown");
        drop(timed);

        // Disconnect the recovered socket, then immediately reset each new TCP connection.
        fault.store(2, Ordering::Relaxed);
        let concurrent_reads = || {
            futures_util::future::join_all((0..32).map(|_| {
                let mut cache = cache.clone();
                async move { cmd("HGET").arg("key").arg("field").exec_async(&mut cache).await }
            }))
        };
        assert!(concurrent_reads().await.into_iter().all(|reply| reply.is_err()));
        assert_eq!(senders(&received, "CONNECT"), [0, 1, 2], "no driver reconnect during cooldown");

        utopia_async::timeout(Duration::from_secs(8), async {
            while senders(&received, "CONNECT").len() < 4 {
                utopia_async::sleep(every).await;
            }
        })
        .await
        .unwrap();
        assert!(concurrent_reads().await.into_iter().all(|reply| reply.is_err()));
        utopia_async::sleep(every * 5).await;
        assert_eq!(senders(&received, "CONNECT"), [0, 1, 2, 3], "only the breaker attempts a replacement");
    }

    /// A spare that can't connect counts as failed and is tried ever less often, while the cache's
    /// connection is timed at every interval. Once its server is back, the next try is timed.
    #[utopia_async::test]
    async fn a_spare_that_cannot_connect_leaves_the_cache_s_connection_timed() {
        let port = tagging_redis(Received::default());
        let serving = redis_client(&local("_APP_CONNECTIONS_CACHE", port).url()).unwrap();
        let serving = ConnectionManager::new(serving).await.unwrap();
        // Bound but not listening: it refuses connections, and no other process gets the port.
        let reserved = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
        reserved.bind(&std::net::SocketAddr::from(([127, 0, 0, 1], 0)).into()).unwrap();
        let closed = reserved.local_addr().unwrap().as_socket().unwrap().port();
        let client = redis_client(&local("_APP_CONNECTIONS_CACHE", closed).url()).unwrap();
        let telemetry = utopia_telemetry::MemoryTelemetry::new();
        let every = Duration::from_millis(20);
        let timed = crate::telemetry::CacheConnections::every(every, &telemetry, serving, client);
        utopia_async::sleep(every * 30).await;
        use utopia_telemetry::Kind::{Counter, Histogram};
        let pings = || telemetry.points(Histogram, "cache.connection.ping").unwrap_or_default();
        let failures = || telemetry.values(Counter, "cache.connection.ping.failures").unwrap_or_default().len();
        let failed = failures();
        assert!((1..=5).contains(&failed), "{failed} failures");
        let timed_pings = telemetry.values(Histogram, "cache.connection.ping").unwrap_or_default().len();
        assert!(timed_pings > failed * 2, "{timed_pings} timed, {failed} failures");

        reserved.listen(128).unwrap();
        tagging_redis_on(reserved.into(), Received::default(), b"+PONG\r\n", None);
        let spare = || pings().iter().any(|p| format!("{p:?}").contains("\"spare\""));
        for _ in 0..200 {
            if spare() {
                break;
            }
            utopia_async::sleep(every).await;
        }
        assert!(spare(), "the spare is timed again");
        assert_eq!(failures(), failed, "by the first try after the server came back");
        drop(timed);
    }

    /// With the default of one cache connection, the locks and pub/sub
    /// still have their own on the same server.
    #[utopia_async::test]
    async fn one_cache_connection_still_leaves_pubsub_its_own() {
        let received = Received::default();
        let port = tagging_redis(received.clone());
        let servers = RedisServers {
            cache: local("_APP_CONNECTIONS_CACHE", port),
            abuse: local("_APP_CONNECTIONS_TIMELIMIT", port),
            locks: local("_APP_CONNECTIONS_LOCKS", port),
            pubsub: local("_APP_CONNECTIONS_PUBSUB", port),
            queue: redis("_APP_CONNECTIONS_QUEUE", "nats"),
        };
        let redis = RedisConnections::open(&servers, 1).await.unwrap();
        let adapter = shared_cache(redis_cache(redis.cache.unwrap(), 0), "");
        assert_eq!(adapter.load("k", 60, "").await.unwrap(), None);
        let mut pubsub = redis.pubsub.unwrap();
        utopia_cache::redis::cmd("PUBLISH").arg("realtime").arg("m").query_async::<i64>(&mut pubsub).await.unwrap();
        let mut locks = redis.locks;
        utopia_cache::redis::cmd("SET").arg("lock").arg("1").query_async::<()>(&mut locks).await.unwrap();
        let cache = senders(&received, "HGET");
        assert_ne!(senders(&received, "SET"), cache, "the locks have their own");
        assert_ne!(senders(&received, "PUBLISH"), cache, "pub/sub has its own");
        let opened: HashSet<usize> = received.lock().unwrap().iter().map(|(n, _)| *n).collect();
        assert_eq!(opened.len(), 3);
    }

    /// Each failed command of the cache counts once by its reason, a pipeline's too; one the cache
    /// answers with the script itself does not.
    #[utopia_async::test]
    async fn failed_cache_commands_count_by_reason() {
        use utopia_cache::redis::aio::ConnectionLike;
        use utopia_cache::redis::{Cmd, Pipeline, RedisError, RedisFuture, Value, cmd};
        use utopia_telemetry::Kind::Counter;

        /// Answers a command as its name says.
        #[derive(Clone)]
        struct Answers;
        fn answer(name: &[u8]) -> Result<Value, RedisError> {
            use utopia_cache::redis::{ErrorKind, ServerErrorKind};
            Err(match name {
                b"LATE" => std::io::Error::from(std::io::ErrorKind::TimedOut).into(),
                b"LOST" => std::io::Error::from(std::io::ErrorKind::BrokenPipe).into(),
                b"SCRIPT" => (ErrorKind::Server(ServerErrorKind::NoScript), "no script").into(),
                b"REFUSED" => (ErrorKind::Server(ServerErrorKind::ReadOnly), "read only").into(),
                _ => return Ok(Value::Okay),
            })
        }
        impl ConnectionLike for Answers {
            fn req_packed_command<'a>(&'a mut self, cmd: &'a Cmd) -> RedisFuture<'a, Value> {
                let Some(utopia_cache::redis::Arg::Simple(name)) = cmd.args_iter().next() else { unreachable!() };
                Box::pin(std::future::ready(answer(name)))
            }
            fn req_packed_commands<'a>(
                &'a mut self,
                cmd: &'a Pipeline,
                _: usize,
                _: usize,
            ) -> RedisFuture<'a, Vec<Value>> {
                Box::pin(async move {
                    let mut answers = Vec::new();
                    for cmd in cmd.cmd_iter() {
                        answers.push(self.req_packed_command(cmd).await?);
                    }
                    Ok(answers)
                })
            }
            fn get_db(&self) -> i64 {
                0
            }
        }

        let telemetry = utopia_telemetry::MemoryTelemetry::new();
        let mut connection = crate::telemetry::CountedConnection::new(Answers, &telemetry);
        let counted = || {
            let points = telemetry.points(Counter, "cache.command.failures").unwrap();
            ["timeout", "connection", "other"].map(|reason| {
                let ours = |point: &&utopia_telemetry::Point| {
                    point.attributes == [("reason".to_owned(), reason.to_owned().into())]
                };
                let values: Vec<_> = points.iter().filter(ours).map(|point| point.value).collect();
                values
            })
        };
        let zero = || vec![0_i64.into()];
        cmd("GET").exec_async(&mut connection).await.unwrap();
        cmd("SCRIPT").exec_async(&mut connection).await.unwrap_err();
        assert_eq!(counted(), [zero(), zero(), zero()]);
        for name in ["LATE", "LOST", "REFUSED"] {
            cmd(name).exec_async(&mut connection).await.unwrap_err();
        }
        let one = || vec![0_i64.into(), 1_i64.into()];
        assert_eq!(counted(), [one(), one(), one()]);
        let mut pipeline = Pipeline::new();
        pipeline.cmd("GET").cmd("LATE").cmd("GET");
        pipeline.exec_async(&mut connection).await.unwrap_err();
        assert_eq!(counted(), [vec![0_i64.into(), 1_i64.into(), 3_i64.into()], one(), one()]);
    }

    /// A pool of `size` connections that counts how many it opens and fails
    /// to open the ones `fails` picks (by their order).
    fn counted(
        size: usize,
        fails: fn(usize) -> bool,
    ) -> (utopia_pools::Pool<u64, utopia_pools::Channel<u64>>, Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let attempts = Arc::new(AtomicUsize::new(0));
        let counter = attempts.clone();
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            "database_db_main",
            size,
            move || {
                let n = counter.fetch_add(1, Ordering::SeqCst);
                async move {
                    utopia_async::sleep(Duration::from_millis(50)).await;
                    if fails(n) { Err("refused") } else { Ok(n as u64) }
                }
            },
            10.0,
        )
        .unwrap();
        (pool, attempts)
    }

    /// Every pooled connection is open and idle after boot, opened
    /// together rather than one after another.
    #[utopia_async::test]
    async fn the_pool_opens_every_connection_at_boot() {
        use utopia_pools::Adapter;
        let (pool, attempts) = counted(8, |_| false);
        let started = std::time::Instant::now();
        assert_eq!(fill(&pool).await, 8);
        assert!(started.elapsed() < Duration::from_millis(4 * 50), "opened one after another");
        assert_eq!(attempts.load(std::sync::atomic::Ordering::SeqCst), 8);
        assert!(pool.is_full());
        assert_eq!(pool.adapter().count(), 8, "every connection idle");

        // A request then takes an open connection; nothing more is opened.
        let connection = pool.pop().await.unwrap();
        pool.reclaim(&connection);
        assert_eq!(attempts.load(std::sync::atomic::Ordering::SeqCst), 8);
    }

    /// A connection that fails to open at boot does not fail the boot: its
    /// slot stays free and the first request that needs it opens it.
    #[utopia_async::test]
    async fn a_connection_that_fails_to_open_is_opened_later() {
        use utopia_pools::Adapter;
        let (pool, attempts) = counted(4, |n| n == 1);
        assert_eq!(fill(&pool).await, 3);
        assert_eq!(pool.adapter().count(), 3);
        assert!(pool.is_full(), "the failed slot is free");
        let taken: Vec<_> = futures_util::future::join_all((0..4).map(|_| pool.pop())).await;
        assert!(taken.iter().all(Result::is_ok));
        assert_eq!(attempts.load(std::sync::atomic::Ordering::SeqCst), 5);
    }

    #[test]
    fn each_scheme_opens_the_adapter_and_server_php_opens() {
        assert!(matches!(engine_of("mariadb"), Some(Engine::MariaDb)));
        assert!(matches!(engine_of("mysql"), Some(Engine::MySql)));
        assert!(matches!(engine_of("postgresql"), Some(Engine::Postgres)));
        assert!(matches!(engine_of("postgres"), Some(Engine::Postgres)));
        assert!(engine_of("mongodb").is_none());
        assert_eq!(backend_of("mongodb"), Some(Backend::Mongo));
        assert_eq!(backend_of("postgresql"), Some(Backend::Sql(Engine::Postgres)));
        assert_eq!(backend_of("sqlite"), None);
        let mongo = mongo_config(&dsn("mongodb", 27017));
        assert_eq!(
            (mongo.host.as_str(), mongo.port, mongo.database.as_str(), mongo.tls),
            ("db", 27017, "appwrite", false)
        );

        let mariadb = driver_config(&dsn("mariadb", 3306), Engine::MariaDb);
        assert_eq!(mariadb, DriverConfig::mysql("db", 3306).user("user").password("password").database("appwrite"));
        assert_eq!(mariadb.timeout, Duration::from_secs(3));
        assert_eq!(
            driver_config(&dsn("mysql", 3307), Engine::MySql),
            DriverConfig::mysql("db", 3307).user("user").password("password").database("appwrite")
        );
        assert_eq!(
            driver_config(&dsn("postgresql", 5432), Engine::Postgres),
            DriverConfig::postgres("db", 5432).user("user").password("password").database("appwrite")
        );
    }
}
