//! The platform's and the projects' databases, as `Appwrite\Database\Factory` opens them.

use std::collections::HashMap;
use std::sync::Arc;

use utopia_cache::Cache;
use utopia_database::adapter::mongo::{Mongo, from_client as mongo_err};
use utopia_database::adapter::pool::{Pool as DbPool, Pooled};
use utopia_database::adapter::sql::driver::Config as DriverConfig;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::hook::{Permissions, Tenancy};
use utopia_database::value::{Str as DbStr, Value as DbValue};
use utopia_database::{Adapter, Authorization, Database, Document, PermissionType, Query};
use utopia_dsn::Dsn;
use utopia_pools::{Channel, Pool as ResourcePool};

use crate::config::{Config, dsn_schema};
use crate::document::Attributes as _;
use crate::message::ProjectKey;

/// The project collections this worker touches, which shared tables hold once for every project.
const GLOBAL_COLLECTIONS: &[&str] = &[
    "buckets",
    "videos",
    "videosCaptions",
    "videosCaptionsSegments",
    "videosDrmKeys",
    "videosRenditions",
    "videosRenditionsSegments",
    "videosTimelines",
];

/// `APP_LIMIT_SUBQUERY`.
const LIMIT: i64 = 1000;

/// `APP_VIDEOS_SUBQUERIES`: the nested lists of a video, rendition or caption. No job uses them.
pub const SUBQUERIES: &[&str] =
    &["subQueryRenditions", "subQueryCaptions", "subQueryRenditionSegments", "subQueryCaptionSegments"];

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

/// A project as the platform database has it.
#[derive(Debug, Clone, Default)]
pub struct Project {
    pub id: String,
    pub sequence: String,
    pub database: String,
    /// The roles that may read the project, which its console listeners are matched by.
    pub roles: Vec<String>,
    /// `encryptionKeyVersion`: the project key a stored value is written with.
    pub encryption_key_version: i64,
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

    pub fn platform(&self) -> Result<Database, String> {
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

    /// The project `key` names, or `None` once it is gone or its ID is another project's.
    pub async fn find_project(&self, key: &ProjectKey) -> Result<Option<Project>, String> {
        find_project(&self.platform()?, key).await.map_err(|error| format!("get project: {error}"))
    }

    pub fn project(&self, project: &Project) -> Result<Database, String> {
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
        let db = build_database(shard.adapter(hostname), self.cache.clone(), &shard.schema, &namespace, tenant)?;
        // Read by the encrypt filter, so a project's values are sealed without looking its row up again.
        db.set_metadata("projectSequence", DbValue::from(project.sequence.as_str()));
        db.set_metadata("encryptionKeyVersion", DbValue::Int(project.encryption_key_version));
        Ok(db)
    }
}

async fn find_project(platform: &Database, key: &ProjectKey) -> utopia_database::Result<Option<Project>> {
    if key.id.is_empty() {
        return Ok(None);
    }
    let read = platform.get_document("projects", &key.id, Vec::new(), false);
    let row = platform.skip_filters(None::<&[&str]>, read).await?;
    let project = Project {
        id: row.id().to_owned(),
        sequence: row.internal_id(),
        database: row.text("database"),
        roles: row.roles(PermissionType::Read)?,
        encryption_key_version: row.integer("encryptionKeyVersion"),
    };
    let same = key.sequence.is_empty() || key.sequence == project.sequence;
    Ok((!row.is_empty() && same).then_some(project))
}

/// Writes `changes` to a row while `holds` is still true of it, which only one of two runs that race
/// for it can see. Returns whether it did, with the row as written or as found.
pub async fn swap(
    db: &Database,
    collection: &str,
    id: &str,
    holds: impl Fn(&Document) -> bool + Send + Sync,
    changes: &Document,
) -> utopia_database::Result<(bool, Document)> {
    let holds = &holds;
    db.with_transaction(|| async move {
        let current = db.get_document(collection, id, Vec::new(), true).await?;
        if current.is_empty() || !holds(&current) {
            return Ok((false, current));
        }
        Ok((true, db.update_document(collection, id, changes.clone()).await?))
    })
    .await
}

/// Every row of `collection` whose `field` is `value`, up to the most a list holds.
pub async fn matching(
    db: &Database,
    collection: &str,
    field: &str,
    value: &str,
) -> utopia_database::Result<Vec<Document>> {
    let queries = vec![Query::equal(field, [value]), Query::limit(LIMIT)];
    db.find(collection, queries, PermissionType::Read).await
}

/// Deletes every row of `collection` whose `field` is `value`, however many there are.
pub async fn clear(db: &Database, collection: &str, field: &str, value: &str) -> utopia_database::Result<()> {
    loop {
        let rows = matching(db, collection, field, value).await?;
        if rows.is_empty() {
            return Ok(());
        }
        for row in rows {
            db.delete_document(collection, row.id()).await?;
        }
    }
}

fn sequence_value(sequence: &str) -> DbValue {
    match sequence.parse::<i64>() {
        Ok(id) => DbValue::Int(id),
        Err(_) => DbValue::Str(DbStr::from(sequence)),
    }
}

pub(crate) fn build_database(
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
        let globals: Vec<String> = GLOBAL_COLLECTIONS.iter().copied().map(str::to_owned).collect();
        db.set_shared_tables(true).set_global_collections(&globals).set_tenant(tenant_id);
        db.add_hook(Hook::write(Arc::new(Tenancy::default()))).map_err(|e| format!("add tenancy hook: {e}"))?;
    } else {
        db.set_shared_tables(false).set_tenant(DbValue::Null);
    }

    Ok(db)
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

#[cfg(test)]
mod tests {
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
}
