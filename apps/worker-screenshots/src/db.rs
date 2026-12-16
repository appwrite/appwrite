//! Platform and project database access backed by `utopia-database` (`Database`,
//! `hook::Permissions`, `hook::Tenancy`, pooled MySQL/MariaDB/PostgreSQL/MongoDB adapters via
//! `utopia-pools`, and `utopia-cache` document + query invalidation).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use php_std::json::Flags as JsonFlags;
use serde_json::{Map, Value};
use utopia_cache::Cache;
use utopia_database::adapter::mongo::{Mongo, from_client as mongo_err};
use utopia_database::adapter::pool::{Pool as DbPool, Pooled};
use utopia_database::adapter::sql::driver::Config as DriverConfig;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::hook::{Permissions, Tenancy};
use utopia_database::value::{Array as DbArray, ArrayKey, Str as DbStr, Value as DbValue, to_text};
use utopia_database::{Adapter, Authorization, Database, Document, Query};
use utopia_dsn::Dsn;
use utopia_pools::{Channel, Pool as ResourcePool};

use crate::config::{Config, dsn_schema};

/// Project collections touched by `worker-screenshots` (global collections on shared-table pools).
const SCREENSHOT_PROJECT_GLOBAL_COLLECTIONS: &[&str] = &["sites", "deployments"];

/// Filters of the `deployments` collection this worker registers no codec for. Its
/// encrypted attributes are never read here, so they pass through as stored.
const UNREGISTERED: &[&str] = &["encrypt"];

/// Project context carried in the `v1-screenshots` queue message (`Appwrite\Event\Message\ProjectContext`).
#[derive(Debug, Clone, Default)]
pub struct ProjectContext {
    pub id: String,
    pub sequence: String,
    pub team_id: String,
    pub team_internal_id: String,
    pub database: String,
    pub read_permissions: Vec<String>,
}

impl ProjectContext {
    pub fn from_json(value: &Value) -> Self {
        let Some(obj) = value.as_object() else {
            return Self::default();
        };
        let mut read_permissions = vec_of_strings(obj.get("readPermissions"));
        if read_permissions.is_empty()
            && let Some(Value::Array(perms)) = obj.get("$permissions")
        {
            for p in perms {
                if let Some(s) = p.as_str()
                    && let Some(role) = strip_read_permission(s)
                {
                    read_permissions.push(role);
                }
            }
        }
        Self {
            id: val_str(obj.get("$id")),
            sequence: val_str(obj.get("$sequence")),
            team_id: val_str(obj.get("teamId")),
            team_internal_id: val_str(obj.get("teamInternalId")),
            database: val_str(obj.get("database")),
            read_permissions,
        }
    }
}

/// Fresh project row from the platform `projects` collection for `Access::permissions`,
/// Realtime role hydration, and Cloud Zero lookup.
#[derive(Debug, Clone, Default)]
pub struct FreshProject {
    pub team_id: String,
    pub team_internal_id: String,
    /// Full `read("...")` permission strings (matching `Access::permissions($project)`).
    pub read_permission_strings: Vec<String>,
    /// Cloud `projects.labels` array (empty on CE).
    pub labels: Vec<String>,
}

impl FreshProject {
    /// Exact parity with `Appwrite\Screenshots\Access::permissions($project)`.
    pub fn screenshot_permissions(&self) -> Vec<String> {
        if self.team_id.is_empty() {
            return Vec::new();
        }
        self.read_permission_strings.clone()
    }

    /// Role names extracted from `read("...")` permissions (matching `Document::getPermissionsByType(PermissionType::Read)`).
    pub fn read_roles(&self) -> Vec<String> {
        self.read_permission_strings.iter().filter_map(|p| strip_read_permission(p)).collect()
    }
}

/// Deployment proxy rule from the platform `rules` collection.
#[derive(Debug, Clone)]
pub struct RuleRow {
    pub domain: String,
    pub trigger: String,
    pub deployment_id: String,
}

/// Bucket metadata from the platform `buckets` collection.
#[derive(Debug, Clone)]
pub struct BucketRow {
    pub id: String,
    pub sequence: String,
}

/// Site row from the project database.
#[derive(Debug, Clone)]
pub struct SiteRow {
    pub id: String,
    pub framework: String,
}

/// Deployment row from the project database, carrying the full JSON map for Realtime updates.
#[derive(Debug, Clone)]
pub struct DeploymentRow {
    pub id: String,
    pub sequence: String,
    pub resource_id: String,
    pub build_logs: String,
    pub payload: Map<String, Value>,
}

/// File document inserted into `bucket_{bucket_sequence}` on the platform database.
#[derive(Debug, Clone)]
pub struct NewFileRow {
    pub id: String,
    /// Full Appwrite permission strings (e.g. `read("team:abc")`).
    pub permissions: Vec<String>,
    pub bucket_id: String,
    pub bucket_internal_id: String,
    pub name: String,
    pub path: String,
    pub signature: String,
    pub mime_type: String,
    pub size_original: i64,
    pub size_actual: i64,
    pub search: String,
}

/// Abstract database store so `ScreenshotRunner` can be unit-tested without SQL/Redis.
#[async_trait]
pub trait ScreenshotStore: Send + Sync {
    async fn get_deployment(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
    ) -> Result<Option<DeploymentRow>, String>;
    async fn get_site(&self, project: &ProjectContext, site_id: &str) -> Result<Option<SiteRow>, String>;
    async fn find_deployment_rule(
        &self,
        project_sequence: &str,
        deployment_sequence: &str,
    ) -> Result<Option<RuleRow>, String>;
    async fn get_bucket(&self, bucket_id: &str) -> Result<Option<BucketRow>, String>;
    async fn get_project_fresh(&self, project_id: &str) -> Result<Option<FreshProject>, String>;
    async fn find_zero_transfer_secret(
        &self,
        project_sequence: &str,
        team_internal_id: &str,
    ) -> Result<Option<String>, String>;
    async fn append_deployment_logs(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        log_line: &str,
    ) -> Result<Option<DeploymentRow>, String>;
    async fn create_file_document(&self, bucket_sequence: &str, file: &NewFileRow) -> Result<(), String>;
    async fn delete_file_document(&self, bucket_sequence: &str, file_id: &str) -> Result<(), String>;
    async fn update_deployment_screenshots(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<Option<DeploymentRow>, String>;
    /// Shows the screenshots on the site while `deployment_id` is its active deployment. `false` when the site is gone.
    async fn update_site_screenshots(
        &self,
        project: &ProjectContext,
        site_id: &str,
        deployment_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<bool, String>;
}

#[derive(Clone)]
struct ShardPool {
    pool: ResourcePool<Pooled, Channel<Pooled>>,
    schema: String,
}

impl ShardPool {
    async fn connect(name: &str, raw_dsn: &str, default_schema: &str, size: usize) -> Result<Self, String> {
        let dsn = Dsn::parse(raw_dsn).map_err(|e| format!("invalid database DSN: {e}"))?;
        let schema = dsn_schema(raw_dsn, default_schema);

        if dsn.scheme() == "mongodb" {
            let user = dsn.user().map(|u| String::from_utf8_lossy(u).into_owned()).unwrap_or_default();
            let pass = dsn.password().map(|p| String::from_utf8_lossy(p).into_owned()).unwrap_or_default();
            let mut cfg =
                utopia_mongo::Config::new(&schema, dsn.host(), i64::from(dsn.port().unwrap_or(27017)), user, pass);
            if let Ok(Some(auth_source)) = dsn.param("authSource") {
                let auth_source = String::from_utf8_lossy(auth_source);
                if !auth_source.is_empty() {
                    cfg.auth_source = Some(auth_source.into_owned());
                }
            }
            let tls_param = dsn.param("tls").ok().flatten().or_else(|| dsn.param("ssl").ok().flatten());
            if let Some(raw_tls) = tls_param {
                let v = String::from_utf8_lossy(raw_tls);
                if v.eq_ignore_ascii_case("true") || v == "1" {
                    cfg.tls = true;
                }
            }

            let client = Arc::new(
                utopia_mongo::Client::new(cfg)
                    .map_err(mongo_err)
                    .map_err(|e| format!("mongodb client init ({name}): {e}"))?,
            );
            let schema_clone = schema.clone();
            let pool = ResourcePool::new(
                Channel::new(),
                name,
                size.max(1),
                move || {
                    let (client, db_name) = (client.clone(), schema_clone.clone());
                    async move {
                        let adapter = Mongo::new(client).await?;
                        adapter.set_database(&db_name);
                        Ok::<_, utopia_database::Error>(Pooled::new(adapter))
                    }
                },
                10.0,
            )
            .map_err(|e| format!("database pool init ({name}): {e}"))?;

            DbPool::new(pool.clone()).warm().await.map_err(|e| format!("database warm ({name}): {e}"))?;
            return Ok(Self { pool, schema });
        }

        let engine = match dsn.scheme() {
            "mariadb" => Engine::MariaDb,
            "mysql" => Engine::MySql,
            "postgresql" | "postgres" | "pgsql" => Engine::Postgres,
            scheme => return Err(format!("unsupported database scheme '{scheme}'")),
        };
        let mut cfg = match engine {
            Engine::MariaDb | Engine::MySql => DriverConfig::mysql(dsn.host(), dsn.port().unwrap_or(3306)),
            _ => DriverConfig::postgres(dsn.host(), dsn.port().unwrap_or(5432)),
        };
        if let Some(user) = dsn.user() {
            cfg = cfg.user(String::from_utf8_lossy(user).as_ref());
        }
        if let Some(pass) = dsn.password() {
            cfg = cfg.password(String::from_utf8_lossy(pass).as_ref());
        }
        cfg = cfg.database(&schema);

        let schema_clone = schema.clone();
        let pool = ResourcePool::new(
            Channel::new(),
            name,
            size.max(1),
            move || {
                let (cfg, db_name) = (cfg.clone(), schema_clone.clone());
                async move {
                    let adapter = Sql::connect(engine, cfg).await?;
                    adapter.set_database(&db_name);
                    Ok::<_, utopia_database::Error>(Pooled::new(adapter))
                }
            },
            10.0,
        )
        .map_err(|e| format!("database pool init ({name}): {e}"))?;

        DbPool::new(pool.clone()).warm().await.map_err(|e| format!("database warm ({name}): {e}"))?;
        Ok(Self { pool, schema })
    }

    fn adapter(&self, hostname: Option<&str>) -> Arc<dyn Adapter> {
        let adapter = DbPool::new(self.pool.clone());
        if let Some(h) = hostname {
            adapter.set_hostname(h);
        }
        Arc::new(adapter)
    }
}

/// Platform and project database store backed by `utopia-database`.
pub struct Databases {
    platform: ShardPool,
    platform_ns: String,
    shards: HashMap<String, ShardPool>,
    shared_tables: Vec<String>,
    migration_mapping: HashMap<String, String>,
    cache: Arc<Cache>,
    is_cloud: bool,
}

impl Databases {
    pub async fn connect(config: &Config, cache: Arc<Cache>) -> Result<Self, String> {
        let default_schema = config.default_schema();
        let pool_size = usize::try_from(config.concurrency).unwrap_or(1).max(2) * 2;

        let console_dsn = config.platform_db_dsn();
        let platform = ShardPool::connect("console", &console_dsn, &default_schema, pool_size).await?;

        let mut by_dsn: HashMap<String, ShardPool> = HashMap::new();
        let mut shards: HashMap<String, ShardPool> = HashMap::new();
        for entry in config.project_db_dsns() {
            let shard = match by_dsn.get(&entry.dsn) {
                Some(existing) => existing.clone(),
                None => {
                    let connected = ShardPool::connect(&entry.name, &entry.dsn, &default_schema, pool_size).await?;
                    by_dsn.insert(entry.dsn.clone(), connected.clone());
                    connected
                }
            };
            shards.insert(entry.name, shard);
        }

        Ok(Self {
            platform,
            platform_ns: config.platform_namespace(),
            shards,
            shared_tables: config.shared_tables(),
            migration_mapping: config.migration_mapping(),
            cache,
            is_cloud: config.is_cloud(),
        })
    }

    fn platform_db(&self) -> Result<Database, String> {
        // CE names each adapter after its pool (`console`); Cloud leaves the DSN host for cache keys.
        let hostname = (!self.is_cloud).then_some("console");
        build_database(
            self.platform.adapter(hostname),
            self.cache.clone(),
            &self.platform.schema,
            &self.platform_ns,
            None,
        )
    }

    fn project_db(&self, project: &ProjectContext) -> Result<Database, String> {
        let (pool_name, namespace, shared) =
            resolve_shard_target(&project.database, &project.sequence, &self.shared_tables, &self.migration_mapping)?;
        let (resolved_name, shard) = match self.shards.get(&pool_name) {
            Some(s) => (pool_name, s),
            None => match self.shards.get("database_db_main") {
                Some(s) => ("database_db_main".to_owned(), s),
                None => return Err(format!("unknown project database pool '{pool_name}'")),
            },
        };
        let tenant = if shared {
            if project.sequence.is_empty() {
                return Err("empty project sequence for shared-tables pool".to_owned());
            }
            Some(sequence_value(&project.sequence))
        } else {
            None
        };
        let hostname = (!self.is_cloud).then_some(resolved_name.as_str());
        build_database(shard.adapter(hostname), self.cache.clone(), &shard.schema, &namespace, tenant)
    }
}

fn sequence_value(sequence: &str) -> DbValue {
    match sequence.parse::<i64>() {
        Ok(id) => DbValue::Int(id),
        Err(_) => DbValue::Str(DbStr::from(sequence)),
    }
}

fn build_database(
    adapter: Arc<dyn Adapter>,
    cache: Arc<Cache>,
    schema: &str,
    namespace: &str,
    tenant: Option<DbValue>,
) -> Result<Database, String> {
    let db = Database::new(adapter, cache);
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database(schema);
    db.set_drop_unknown_attributes(true);
    db.set_namespace(namespace);
    db.add_hook(Hook::write(Arc::new(Permissions::new()))).map_err(|e| format!("add permissions hook: {e}"))?;

    if let Some(tenant_id) = tenant {
        let globals: Vec<String> = SCREENSHOT_PROJECT_GLOBAL_COLLECTIONS.iter().copied().map(str::to_owned).collect();
        db.set_shared_tables(true).set_global_collections(&globals).set_tenant(tenant_id);
        db.add_hook(Hook::write(Arc::new(Tenancy::default()))).map_err(|e| format!("add tenancy hook: {e}"))?;
    } else {
        db.set_shared_tables(false).set_tenant(DbValue::Null);
    }

    Ok(db)
}

#[async_trait]
impl ScreenshotStore for Databases {
    async fn get_deployment(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
    ) -> Result<Option<DeploymentRow>, String> {
        let db = self.project_db(project)?;
        get_deployment_on(&db, deployment_id).await
    }

    async fn get_site(&self, project: &ProjectContext, site_id: &str) -> Result<Option<SiteRow>, String> {
        let db = self.project_db(project)?;
        get_site_on(&db, site_id).await
    }

    async fn find_deployment_rule(
        &self,
        project_sequence: &str,
        deployment_sequence: &str,
    ) -> Result<Option<RuleRow>, String> {
        let db = self.platform_db()?;
        find_deployment_rule_on(&db, project_sequence, deployment_sequence).await
    }

    async fn get_bucket(&self, bucket_id: &str) -> Result<Option<BucketRow>, String> {
        let db = self.platform_db()?;
        get_bucket_on(&db, bucket_id).await
    }

    async fn get_project_fresh(&self, project_id: &str) -> Result<Option<FreshProject>, String> {
        let db = self.platform_db()?;
        get_project_fresh_on(&db, project_id).await
    }

    async fn find_zero_transfer_secret(
        &self,
        project_sequence: &str,
        team_internal_id: &str,
    ) -> Result<Option<String>, String> {
        let db = self.platform_db()?;
        find_zero_transfer_secret_on(&db, project_sequence, team_internal_id).await
    }

    async fn append_deployment_logs(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        log_line: &str,
    ) -> Result<Option<DeploymentRow>, String> {
        let db = self.project_db(project)?;
        append_deployment_logs_on(&db, deployment_id, log_line).await
    }

    async fn create_file_document(&self, bucket_sequence: &str, file: &NewFileRow) -> Result<(), String> {
        let db = self.platform_db()?;
        create_file_document_on(&db, bucket_sequence, file).await
    }

    async fn delete_file_document(&self, bucket_sequence: &str, file_id: &str) -> Result<(), String> {
        let db = self.platform_db()?;
        delete_file_document_on(&db, bucket_sequence, file_id).await
    }

    async fn update_deployment_screenshots(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<Option<DeploymentRow>, String> {
        let db = self.project_db(project)?;
        update_deployment_screenshots_on(&db, deployment_id, screenshot_light, screenshot_dark).await
    }

    async fn update_site_screenshots(
        &self,
        project: &ProjectContext,
        site_id: &str,
        deployment_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<bool, String> {
        let db = self.project_db(project)?;
        update_site_screenshots_on(&db, site_id, deployment_id, screenshot_light, screenshot_dark).await
    }
}

async fn get_deployment_on(db: &Database, deployment_id: &str) -> Result<Option<DeploymentRow>, String> {
    if deployment_id.is_empty() {
        return Ok(None);
    }
    let doc = db
        .skip_filters(Some(UNREGISTERED), db.get_document("deployments", deployment_id, Vec::new(), false))
        .await
        .map_err(|e| format!("get deployment: {e}"))?;
    if doc.is_empty() { Ok(None) } else { Ok(Some(deployment_from_doc(&doc))) }
}

async fn get_site_on(db: &Database, site_id: &str) -> Result<Option<SiteRow>, String> {
    if site_id.is_empty() {
        return Ok(None);
    }
    let doc = db
        .skip_filters(None::<&[&str]>, db.get_document("sites", site_id, Vec::new(), false))
        .await
        .map_err(|e| format!("get site: {e}"))?;
    if doc.is_empty() {
        return Ok(None);
    }
    Ok(Some(SiteRow { id: doc.id().to_owned(), framework: doc_str(&doc, "framework") }))
}

async fn find_deployment_rule_on(
    db: &Database,
    project_sequence: &str,
    deployment_sequence: &str,
) -> Result<Option<RuleRow>, String> {
    let queries = vec![
        Query::equal("projectInternalId", [project_sequence]),
        Query::equal("type", ["deployment"]),
        Query::equal("deploymentInternalId", [deployment_sequence]),
        Query::equal("owner", ["Appwrite"]),
        Query::order_asc("$sequence", None),
    ];
    let doc =
        db.skip_filters(None::<&[&str]>, db.find_one("rules", queries)).await.map_err(|e| format!("find rule: {e}"))?;
    if doc.is_empty() {
        return Ok(None);
    }
    Ok(Some(RuleRow {
        domain: doc_str(&doc, "domain"),
        trigger: doc_str(&doc, "trigger"),
        deployment_id: doc_str(&doc, "deploymentId"),
    }))
}

async fn get_bucket_on(db: &Database, bucket_id: &str) -> Result<Option<BucketRow>, String> {
    let doc = db
        .skip_filters(None::<&[&str]>, db.get_document("buckets", bucket_id, Vec::new(), false))
        .await
        .map_err(|e| format!("get bucket: {e}"))?;
    if doc.is_empty() {
        return Ok(None);
    }
    Ok(Some(BucketRow { id: doc.id().to_owned(), sequence: doc.sequence().map(to_text).unwrap_or_default() }))
}

async fn get_project_fresh_on(db: &Database, project_id: &str) -> Result<Option<FreshProject>, String> {
    if project_id.is_empty() {
        return Ok(None);
    }
    // `for_update: true` reads past the document cache from the primary, matching Access::project().
    let doc = db
        .skip_filters(None::<&[&str]>, db.get_document("projects", project_id, Vec::new(), true))
        .await
        .map_err(|e| format!("get project: {e}"))?;
    if doc.is_empty() {
        return Ok(None);
    }
    let read_permission_strings: Vec<String> =
        doc.permissions().unwrap_or_default().into_iter().filter(|p| p.starts_with("read(")).collect();
    let labels = doc.array("labels").iter().map(|(_, v)| to_text(v)).filter(|s| !s.is_empty()).collect();
    Ok(Some(FreshProject {
        team_id: doc_str(&doc, "teamId"),
        team_internal_id: doc_str(&doc, "teamInternalId"),
        read_permission_strings,
        labels,
    }))
}

async fn find_zero_transfer_secret_on(
    db: &Database,
    project_sequence: &str,
    team_internal_id: &str,
) -> Result<Option<String>, String> {
    if project_sequence.is_empty() || team_internal_id.is_empty() {
        return Ok(None);
    }
    let team_seq_query = match team_internal_id.parse::<i64>() {
        Ok(id) => Query::equal("$sequence", [id]),
        Err(_) => Query::equal("$sequence", [team_internal_id]),
    };
    let team = db
        .skip_filters(
            None::<&[&str]>,
            db.find_one("teams", vec![team_seq_query, Query::equal("billingPlan", ["zero"])]),
        )
        .await
        .map_err(|e| format!("find zero team: {e}"))?;
    if team.is_empty() {
        return Ok(None);
    }
    let transfer = db
        .skip_filters(
            None::<&[&str]>,
            db.find_one(
                "transfers",
                vec![
                    Query::equal("resourceType", ["projects"]),
                    Query::equal("resourceInternalId", [project_sequence]),
                    Query::equal("senderType", ["teams"]),
                    Query::equal("senderInternalId", [team_internal_id]),
                ],
            ),
        )
        .await
        .map_err(|e| format!("find zero transfer: {e}"))?;
    if transfer.is_empty() {
        return Ok(None);
    }
    let secret = doc_str(&transfer, "secret");
    Ok((!secret.is_empty()).then_some(secret))
}

async fn append_deployment_logs_on(
    db: &Database,
    deployment_id: &str,
    log_line: &str,
) -> Result<Option<DeploymentRow>, String> {
    let existing = db
        .skip_filters(Some(UNREGISTERED), db.get_document("deployments", deployment_id, Vec::new(), false))
        .await
        .map_err(|e| format!("get deployment for logs: {e}"))?;
    if existing.is_empty() {
        return Ok(None);
    }
    let mut build_logs = doc_str(&existing, "buildLogs");
    build_logs.push_str(log_line);

    let patch = Document::from_pairs([("buildLogs", DbValue::Str(DbStr::from(build_logs)))])
        .map_err(|e| format!("build deployment log patch: {e}"))?;
    let updated = db
        .skip_filters(Some(UNREGISTERED), db.update_document("deployments", deployment_id, patch))
        .await
        .map_err(|e| format!("update deployment logs: {e}"))?;
    if updated.is_empty() { Ok(None) } else { Ok(Some(deployment_from_doc(&updated))) }
}

async fn create_file_document_on(db: &Database, bucket_sequence: &str, file: &NewFileRow) -> Result<(), String> {
    let collection = format!("bucket_{bucket_sequence}");
    let perms = DbValue::Array(
        file.permissions
            .iter()
            .enumerate()
            .map(|(i, p)| (ArrayKey::Int(i as i64), DbValue::Str(DbStr::from(p.as_str()))))
            .collect(),
    );
    let mut metadata = DbArray::new();
    metadata.set(ArrayKey::from("content_type"), DbValue::Str(DbStr::from(file.mime_type.as_str())));

    let doc = Document::from_pairs([
        ("$id", DbValue::Str(DbStr::from(file.id.as_str()))),
        ("$permissions", perms),
        ("bucketId", DbValue::Str(DbStr::from(file.bucket_id.as_str()))),
        ("bucketInternalId", DbValue::Str(DbStr::from(file.bucket_internal_id.as_str()))),
        ("name", DbValue::Str(DbStr::from(file.name.as_str()))),
        ("path", DbValue::Str(DbStr::from(file.path.as_str()))),
        ("signature", DbValue::Str(DbStr::from(file.signature.as_str()))),
        ("mimeType", DbValue::Str(DbStr::from(file.mime_type.as_str()))),
        ("sizeOriginal", DbValue::Int(file.size_original)),
        ("sizeActual", DbValue::Int(file.size_actual)),
        ("algorithm", DbValue::Str(DbStr::from("none"))),
        ("comment", DbValue::Str(DbStr::from(""))),
        ("chunksTotal", DbValue::Int(1)),
        ("chunksUploaded", DbValue::Int(1)),
        ("openSSLVersion", DbValue::Null),
        ("openSSLCipher", DbValue::Null),
        ("openSSLTag", DbValue::Null),
        ("openSSLIV", DbValue::Null),
        ("search", DbValue::Str(DbStr::from(file.search.as_str()))),
        ("metadata", DbValue::Array(metadata)),
    ])
    .map_err(|e| format!("build screenshot file doc: {e}"))?;

    db.create_document(&collection, doc).await.map_err(|e| format!("create screenshot file: {e}"))?;
    Ok(())
}

async fn delete_file_document_on(db: &Database, bucket_sequence: &str, file_id: &str) -> Result<(), String> {
    if bucket_sequence.is_empty() || file_id.is_empty() {
        return Ok(());
    }
    let collection = format!("bucket_{bucket_sequence}");
    db.delete_document(&collection, file_id).await.map_err(|e| format!("delete screenshot file: {e}"))?;
    Ok(())
}

async fn update_deployment_screenshots_on(
    db: &Database,
    deployment_id: &str,
    screenshot_light: &str,
    screenshot_dark: &str,
) -> Result<Option<DeploymentRow>, String> {
    let patch = Document::from_pairs([
        ("screenshotLight", DbValue::Str(DbStr::from(screenshot_light))),
        ("screenshotDark", DbValue::Str(DbStr::from(screenshot_dark))),
    ])
    .map_err(|e| format!("build deployment screenshot patch: {e}"))?;
    let updated = db
        .skip_filters(Some(UNREGISTERED), db.update_document("deployments", deployment_id, patch))
        .await
        .map_err(|e| format!("update deployment screenshots: {e}"))?;
    if updated.is_empty() { Ok(None) } else { Ok(Some(deployment_from_doc(&updated))) }
}

async fn update_site_screenshots_on(
    db: &Database,
    site_id: &str,
    deployment_id: &str,
    screenshot_light: &str,
    screenshot_dark: &str,
) -> Result<bool, String> {
    let patch = Document::from_pairs([
        ("deploymentScreenshotDark", DbValue::Str(DbStr::from(screenshot_dark))),
        ("deploymentScreenshotLight", DbValue::Str(DbStr::from(screenshot_light))),
    ])
    .map_err(|e| format!("build site screenshot patch: {e}"))?;

    // Every build is captured, but the site shows its active deployment. The row lock keeps an
    // activation from landing between the check and the write.
    let update = db.with_transaction(|| {
        let patch = patch.clone();
        async move {
            let site = db.get_document("sites", site_id, Vec::new(), true).await?;
            if site.is_empty() {
                return Ok(false);
            }
            if doc_str(&site, "deploymentId") != deployment_id {
                return Ok(true);
            }
            Ok(!db.update_document("sites", site_id, patch).await?.is_empty())
        }
    });
    db.skip_filters(None::<&[&str]>, update).await.map_err(|e| format!("update site screenshots: {e}"))
}

fn deployment_from_doc(doc: &Document) -> DeploymentRow {
    let id = doc.id().to_owned();
    let sequence = doc.sequence().map(to_text).unwrap_or_default();
    let resource_id = doc_str(doc, "resourceId");
    let build_logs = doc_str(doc, "buildLogs");
    let payload = document_to_json_map(doc);
    DeploymentRow { id, sequence, resource_id, build_logs, payload }
}

fn document_to_json_map(doc: &Document) -> Map<String, Value> {
    let encoded =
        php_std::json::encode(&php_std::Value::Array(doc.plain_copy()), JsonFlags::NONE, 512).unwrap_or_default();
    match serde_json::from_str::<Value>(&encoded) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn doc_str(doc: &Document, key: &str) -> String {
    match doc.get(key) {
        Some(DbValue::Null) | None => String::new(),
        Some(v) => to_text(v),
    }
}

/// Resolves a project's `database` attribute (`appwrite://database_foo?namespace=_1` or `database_foo`)
/// into `(pool_name, table_namespace, is_shared_tables)`.
pub fn resolve_shard_target(
    project_database: &str,
    project_sequence: &str,
    shared_tables: &[String],
    migration_mapping: &HashMap<String, String>,
) -> Result<(String, String, bool), String> {
    let raw = if project_database.is_empty() { "database_db_main" } else { project_database };
    let dsn = Dsn::parse(raw)
        .or_else(|_| Dsn::parse(&format!("mysql://{raw}")))
        .map_err(|e| format!("invalid project database DSN '{raw}': {e}"))?;
    let host = dsn.host();
    let mut pool_name = if host.starts_with("database_") { host.to_owned() } else { format!("database_{host}") };
    if let Some(mapped) = migration_mapping.get(&pool_name) {
        pool_name = mapped.clone();
    }
    let shared = shared_tables.iter().any(|s| s == &pool_name);
    let namespace = if shared {
        match dsn.param("namespace") {
            Ok(Some(ns)) => String::from_utf8_lossy(ns).into_owned(),
            _ => String::new(),
        }
    } else {
        format!("_{project_sequence}")
    };
    Ok((pool_name, namespace, shared))
}

fn strip_read_permission(perm: &str) -> Option<String> {
    let inner = perm.strip_prefix("read(")?.strip_suffix(')')?;
    Some(inner.replace('"', ""))
}

fn val_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_owned(),
        _ => String::new(),
    }
}

fn vec_of_strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(items)) => items.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use utopia_cache::Memory as MemoryCache;
    use utopia_database::adapter::memory::Memory as MemoryAdapter;
    use utopia_database::attribute::Attribute;
    use utopia_database::collection::Collection;

    use super::*;

    #[test]
    fn resolves_shared_and_dedicated_project_shards() {
        let shared = vec!["database_selfhosted_fra1_2".to_owned()];
        let mapping =
            HashMap::from([("database_selfhosted_fra1_1".to_owned(), "database_selfhosted_fra1_2".to_owned())]);

        let (pool, ns, is_shared) =
            resolve_shard_target("appwrite://database_selfhosted_fra1_2?namespace=_1", "42", &shared, &HashMap::new())
                .unwrap();
        assert_eq!(pool, "database_selfhosted_fra1_2");
        assert_eq!(ns, "_1");
        assert!(is_shared);

        let (pool2, ns2, is_shared2) =
            resolve_shard_target("appwrite://database_selfhosted_fra1_1?namespace=_1", "42", &shared, &mapping)
                .unwrap();
        assert_eq!(pool2, "database_selfhosted_fra1_2");
        assert_eq!(ns2, "_1");
        assert!(is_shared2);

        let (pool3, ns3, is_shared3) = resolve_shard_target("", "42", &shared, &HashMap::new()).unwrap();
        assert_eq!(pool3, "database_db_main");
        assert_eq!(ns3, "_42");
        assert!(!is_shared3);
    }

    #[test]
    fn fresh_project_access_permissions_match_access_php() {
        let with_team = FreshProject {
            team_id: "team1".to_owned(),
            team_internal_id: "7".to_owned(),
            read_permission_strings: vec![r#"read("team:team1")"#.to_owned()],
            labels: vec!["zero".to_owned()],
        };
        assert_eq!(with_team.screenshot_permissions(), vec![r#"read("team:team1")"#]);
        assert_eq!(with_team.read_roles(), vec!["team:team1"]);

        let without_team = FreshProject {
            team_id: String::new(),
            team_internal_id: String::new(),
            read_permission_strings: vec![r#"read("any")"#.to_owned()],
            labels: Vec::new(),
        };
        assert!(without_team.screenshot_permissions().is_empty());
    }

    #[tokio::test]
    async fn utopia_database_roundtrip_for_deployments_sites_rules_and_bucket_files() {
        let adapter: Arc<dyn Adapter> = Arc::new(MemoryAdapter::new());
        let cache = Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
        let db = build_database(adapter, cache, "appwrite", "_console", None).unwrap();
        db.create(None).await.unwrap();

        let make_col = |id: &str, attrs: Vec<Attribute>| {
            Collection::create(id, id, attrs, Vec::new(), None, true, DbArray::new()).unwrap()
        };

        // Create minimal collections mirroring Appwrite's schema.
        db.create_collection(make_col(
            "deployments",
            vec![
                Attribute::string("resourceId", 255),
                Attribute::string("buildLogs", 1_000_000),
                Attribute::string("screenshotLight", 32),
                Attribute::string("screenshotDark", 32),
                Attribute::string("overrides", 16_384).filters(["json", "encrypt"]),
            ],
        ))
        .await
        .unwrap();
        db.create_collection(make_col(
            "sites",
            vec![
                Attribute::string("framework", 64),
                Attribute::string("deploymentId", 64),
                Attribute::string("deploymentScreenshotLight", 32),
                Attribute::string("deploymentScreenshotDark", 32),
            ],
        ))
        .await
        .unwrap();
        db.create_collection(make_col(
            "rules",
            vec![
                Attribute::string("projectInternalId", 64),
                Attribute::string("type", 64),
                Attribute::string("deploymentInternalId", 64),
                Attribute::string("owner", 64),
                Attribute::string("domain", 255),
                Attribute::string("trigger", 64),
                Attribute::string("deploymentId", 64),
            ],
        ))
        .await
        .unwrap();
        db.create_collection(make_col(
            "bucket_9",
            vec![
                Attribute::string("bucketId", 255),
                Attribute::string("bucketInternalId", 255).required(true),
                Attribute::string("name", 2048),
                Attribute::string("path", 2048),
                Attribute::string("signature", 2048),
                Attribute::string("mimeType", 255),
                Attribute::string("metadata", 75_000).filters(["json"]),
                Attribute::integer("sizeOriginal"),
                Attribute::integer("sizeActual"),
                Attribute::string("algorithm", 64),
                Attribute::string("comment", 2048),
                Attribute::string("openSSLVersion", 64),
                Attribute::string("openSSLCipher", 64),
                Attribute::string("openSSLTag", 2048),
                Attribute::string("openSSLIV", 2048),
                Attribute::integer("chunksTotal"),
                Attribute::integer("chunksUploaded"),
                Attribute::string("search", 16_384),
            ],
        ))
        .await
        .unwrap();

        let mut sealed = DbArray::new();
        sealed.set(ArrayKey::from("data"), DbValue::from("ciphertext"));
        let dep = db
            .skip_filters(
                Some(UNREGISTERED),
                db.create_document(
                    "deployments",
                    Document::from_pairs([
                        ("$id", DbValue::from("dep1")),
                        ("resourceId", DbValue::from("site1")),
                        ("buildLogs", DbValue::from("built\n")),
                        ("overrides", DbValue::Array(sealed)),
                    ])
                    .unwrap(),
                ),
            )
            .await
            .unwrap();
        let dep_seq = dep.sequence().map(to_text).unwrap();
        assert!(
            db.get_document("deployments", "dep1", Vec::new(), false).await.is_err(),
            "the fixture must hold a value only the encrypt filter can decode"
        );
        assert!(get_deployment_on(&db, "dep1").await.unwrap().is_some());

        db.create_document(
            "sites",
            Document::from_pairs([
                ("$id", DbValue::from("site1")),
                ("framework", DbValue::from("vue")),
                ("deploymentId", DbValue::from("dep1")),
            ])
            .unwrap(),
        )
        .await
        .unwrap();

        db.create_document(
            "rules",
            Document::from_pairs([
                ("$id", DbValue::from("r1")),
                ("projectInternalId", DbValue::from("42")),
                ("type", DbValue::from("deployment")),
                ("deploymentInternalId", DbValue::from(dep_seq.as_str())),
                ("owner", DbValue::from("Appwrite")),
                ("domain", DbValue::from("dep1.appwrite.network")),
                ("trigger", DbValue::from("deployment")),
                ("deploymentId", DbValue::from("dep1")),
            ])
            .unwrap(),
        )
        .await
        .unwrap();

        let rule = find_deployment_rule_on(&db, "42", &dep_seq).await.unwrap().unwrap();
        assert_eq!(rule.domain, "dep1.appwrite.network");

        let logged = append_deployment_logs_on(&db, "dep1", "captured\n").await.unwrap().unwrap();
        assert_eq!(logged.build_logs, "built\ncaptured\n");
        assert_eq!(logged.payload["buildLogs"], "built\ncaptured\n");

        let file = NewFileRow {
            id: "file1".to_owned(),
            permissions: vec![r#"read("team:t1")"#.to_owned()],
            bucket_id: "screenshots".to_owned(),
            bucket_internal_id: "9".to_owned(),
            name: "file1.png".to_owned(),
            path: "/storage/uploads/app-p1/screenshots/file1.png".to_owned(),
            signature: "abc".to_owned(),
            mime_type: "image/png".to_owned(),
            size_original: 12,
            size_actual: 12,
            search: "file1 file1.png".to_owned(),
        };
        create_file_document_on(&db, "9", &file).await.unwrap();
        let stored_file = db.get_document("bucket_9", "file1", Vec::new(), false).await.unwrap();
        assert_eq!(stored_file.id(), "file1");
        assert_eq!(stored_file.permissions().unwrap(), vec![r#"read("team:t1")"#]);

        let updated_dep = update_deployment_screenshots_on(&db, "dep1", "file1", "file2").await.unwrap().unwrap();
        assert_eq!(updated_dep.payload["screenshotLight"], "file1");
        assert_eq!(updated_dep.payload["screenshotDark"], "file2");
        assert_eq!(
            updated_dep.payload["overrides"],
            serde_json::json!({"data": "ciphertext"}),
            "sealed overrides are written back as they were stored"
        );

        assert!(update_site_screenshots_on(&db, "site1", "dep1", "file1", "file2").await.unwrap());
        assert!(!update_site_screenshots_on(&db, "missing-site", "dep1", "file1", "file2").await.unwrap());

        // A deployment that is not the active one leaves the site's screenshots alone.
        assert!(update_site_screenshots_on(&db, "site1", "dep2", "file3", "file4").await.unwrap());
        let site = db.get_document("sites", "site1", Vec::new(), false).await.unwrap();
        assert_eq!(doc_str(&site, "deploymentScreenshotLight"), "file1");
        assert_eq!(doc_str(&site, "deploymentScreenshotDark"), "file2");

        delete_file_document_on(&db, "9", "file1").await.unwrap();
        assert!(db.get_document("bucket_9", "file1", Vec::new(), false).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn cloud_v2_cache_namespace_purges_shared_deployment_cache() {
        use utopia_config::{Config as _, Environment};

        let backing = Arc::new(MemoryCache::new());
        let api_cache = Arc::new(Cache::from_dyn(backing.clone()).with_namespace("v2:"));
        let cfg = Config::load(&[&Environment::from_iter([("_APP_EDITION", "cloud")])]).unwrap();
        let worker_cache = crate::configure_cache(Cache::from_dyn(backing), &cfg);
        let adapter: Arc<dyn Adapter> = Arc::new(MemoryAdapter::new());

        let api_db = build_database(adapter.clone(), api_cache, "appwrite", "_42", None).unwrap();
        let worker_db = build_database(adapter, worker_cache, "appwrite", "_42", None).unwrap();
        api_db.create(None).await.unwrap();

        api_db
            .create_collection(
                Collection::create(
                    "deployments",
                    "deployments",
                    vec![
                        Attribute::string("resourceId", 64),
                        Attribute::string("buildLogs", 100_000),
                        Attribute::string("screenshotLight", 32),
                        Attribute::string("screenshotDark", 32),
                    ],
                    Vec::new(),
                    None,
                    true,
                    DbArray::new(),
                )
                .unwrap(),
            )
            .await
            .unwrap();

        api_db
            .create_document(
                "deployments",
                Document::from_pairs([("$id", DbValue::from("dep1")), ("buildLogs", DbValue::from("built\n"))])
                    .unwrap(),
            )
            .await
            .unwrap();

        // Populate Cloud's v2: cache as the API does when polling a deployment.
        let cached = api_db.get_document("deployments", "dep1", Vec::new(), false).await.unwrap();
        assert_eq!(doc_str(&cached, "screenshotLight"), "");

        update_deployment_screenshots_on(&worker_db, "dep1", "light1", "dark1").await.unwrap().unwrap();

        // The API handle must observe the updated screenshots rather than a stale v2: entry.
        let fresh = api_db.get_document("deployments", "dep1", Vec::new(), false).await.unwrap();
        assert_eq!(doc_str(&fresh, "screenshotLight"), "light1");
        assert_eq!(doc_str(&fresh, "screenshotDark"), "dark1");
    }

    #[tokio::test]
    async fn shared_tables_supports_non_numeric_tenant_ids() {
        assert_eq!(sequence_value("42"), DbValue::Int(42));
        assert_eq!(sequence_value("65a1b2c3d4e5f60708090a0b"), DbValue::Str(DbStr::from("65a1b2c3d4e5f60708090a0b")));

        let adapter: Arc<dyn Adapter> = Arc::new(MemoryAdapter::new());
        let cache = Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
        let tenant_a = "65a1b2c3d4e5f60708090a0b";
        let tenant_b = "65a1b2c3d4e5f60708090a0c";

        // Initialize shared-table global collection schema once with no tenant, matching Appwrite shard setup.
        let setup_db = build_database(adapter.clone(), cache.clone(), "appwrite", "_1", None).unwrap();
        setup_db.set_shared_tables(true);
        setup_db.create(None).await.unwrap();
        setup_db
            .create_collection(
                Collection::create(
                    "deployments",
                    "deployments",
                    vec![
                        Attribute::string("resourceId", 64),
                        Attribute::string("buildLogs", 100_000),
                        Attribute::string("screenshotLight", 32),
                        Attribute::string("screenshotDark", 32),
                    ],
                    Vec::new(),
                    None,
                    true,
                    DbArray::new(),
                )
                .unwrap(),
            )
            .await
            .unwrap();

        let db_a =
            build_database(adapter.clone(), cache.clone(), "appwrite", "_1", Some(sequence_value(tenant_a))).unwrap();
        db_a.create_document(
            "deployments",
            Document::from_pairs([("$id", DbValue::from("dep1")), ("resourceId", DbValue::from("site1"))]).unwrap(),
        )
        .await
        .unwrap();

        // Tenant A reads and updates its own shared-table deployment.
        let found = get_deployment_on(&db_a, "dep1").await.unwrap().unwrap();
        assert_eq!(found.resource_id, "site1");

        let updated = update_deployment_screenshots_on(&db_a, "dep1", "light1", "dark1").await.unwrap().unwrap();
        assert_eq!(updated.payload["screenshotLight"], "light1");
        assert_eq!(updated.payload["screenshotDark"], "dark1");

        // Another ObjectId tenant on the same shared table cannot see tenant A's deployment.
        let db_b =
            build_database(adapter.clone(), cache.clone(), "appwrite", "_1", Some(sequence_value(tenant_b))).unwrap();
        assert!(get_deployment_on(&db_b, "dep1").await.unwrap().is_none());

        // Switching back to tenant A still reads the updated deployment.
        let db_a_reopened = build_database(adapter, cache, "appwrite", "_1", Some(sequence_value(tenant_a))).unwrap();
        let reopened = get_deployment_on(&db_a_reopened, "dep1").await.unwrap().unwrap();
        assert_eq!(reopened.payload["screenshotLight"], "light1");
        assert_eq!(reopened.payload["screenshotDark"], "dark1");
    }
}
