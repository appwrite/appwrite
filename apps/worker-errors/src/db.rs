//! The platform's and the projects' databases, as `Appwrite\Database\Factory` opens them.

use std::collections::HashMap;
use std::sync::Arc;

use utopia_cache::Cache;
use utopia_database::adapter::pool::{Pool as DbPool, PoolOptions, Pooled};
use utopia_database::database::Hook;
use utopia_database::hook::{Permissions, Tenancy};
use utopia_database::value::{Str, Value, to_text};
use utopia_database::{Adapter, Authorization, Database};
use utopia_dsn::Dsn;
use utopia_pools::Channel;

use crate::config::{Config, dsn_schema};

type Pool = DbPool<Channel<Pooled>>;

/// The project collections this worker reads or writes, which shared tables hold once for every
/// project.
const GLOBAL_COLLECTIONS: &[&str] = &["deployments", "errorIssues", "errorReleases"];

/// A project as the platform database has it.
#[derive(Debug, Clone, Default)]
pub struct Project {
    pub sequence: String,
    pub database: String,
    /// The project's `errors` service switch, on unless it is set off.
    pub errors: bool,
}

pub struct Databases {
    platform: (Pool, String),
    shards: HashMap<String, (Pool, String)>,
    namespace: String,
    shared_tables: Vec<String>,
    migration_mapping: HashMap<String, String>,
    cache: Arc<Cache>,
    is_cloud: bool,
}

impl Databases {
    pub async fn connect(config: &Config, cache: Arc<Cache>) -> Result<Self, String> {
        let schema = config.default_schema();
        let open = async |name: &str, dsn: &str| {
            let pool = DbPool::connect(dsn, PoolOptions::new(name).size(4))
                .await
                .map_err(|error| format!("database {name}: {error}"))?;
            Ok::<_, String>((pool, dsn_schema(dsn, &schema)))
        };
        let platform = open("console", &config.platform_db_dsn()).await?;
        let mut by_dsn: HashMap<String, (Pool, String)> = HashMap::new();
        let mut shards = HashMap::new();
        for shard in config.project_db_dsns() {
            let opened = match by_dsn.get(&shard.dsn) {
                Some((pool, schema)) => (pool.handle(), schema.clone()),
                None => {
                    let opened = open(&shard.name, &shard.dsn).await?;
                    by_dsn.insert(shard.dsn.clone(), (opened.0.handle(), opened.1.clone()));
                    opened
                }
            };
            shards.insert(shard.name, opened);
        }
        Ok(Self {
            platform,
            shards,
            namespace: config.platform_namespace(),
            shared_tables: config.shared_tables(),
            migration_mapping: config.migration_mapping(),
            cache,
            is_cloud: config.is_cloud(),
        })
    }

    /// The project whose ID is `id`, or `None` once it is gone or `sequence` is another project's.
    pub async fn project(&self, id: &str, sequence: &str) -> Result<Option<Project>, String> {
        let (pool, schema) = &self.platform;
        let platform =
            build_database(self.adapter(pool, "console"), self.cache.clone(), schema, &self.namespace, None)?;
        let read = platform.get_document("projects", id, Vec::new(), false);
        let row =
            platform.skip_filters(None::<&[&str]>, read).await.map_err(|error| format!("get project: {error}"))?;
        let project = Project {
            sequence: row.sequence().map(to_text).unwrap_or_default(),
            database: row.get("database").map(to_text).unwrap_or_default(),
            // Read past the filters, `services` is the JSON text of its switches.
            errors: row
                .get("services")
                .map(to_text)
                .and_then(|services| serde_json::from_str::<serde_json::Value>(&services).ok())
                .is_none_or(|services| services["errors"] != false),
        };
        Ok((!row.is_empty() && project.sequence == sequence).then_some(project))
    }

    /// The database holding `project`'s collections.
    pub fn of(&self, project: &Project) -> Result<Database, String> {
        let (name, namespace, shared) =
            resolve_shard_target(&project.database, &project.sequence, &self.shared_tables, &self.migration_mapping)?;
        let (name, (pool, schema)) = match self.shards.get_key_value(&name) {
            Some(shard) => shard,
            None => self
                .shards
                .get_key_value("database_db_main")
                .ok_or(format!("unknown project database pool '{name}'"))?,
        };
        let tenant = shared.then(|| match project.sequence.parse::<i64>() {
            Ok(id) => Value::Int(id),
            Err(_) => Value::Str(Str::from(project.sequence.as_str())),
        });
        build_database(self.adapter(pool, name), self.cache.clone(), schema, &namespace, tenant)
    }

    fn adapter(&self, pool: &Pool, name: &str) -> Arc<dyn Adapter> {
        let handle = pool.handle();
        // CE names each adapter after its pool (`console`); Cloud leaves the DSN host for cache keys.
        if !self.is_cloud {
            handle.set_hostname(name);
        }
        Arc::new(handle)
    }
}

pub fn build_database(
    adapter: Arc<dyn Adapter>,
    cache: Arc<Cache>,
    schema: &str,
    namespace: &str,
    tenant: Option<Value>,
) -> Result<Database, String> {
    let db = Database::new(adapter, cache);
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database(schema);
    db.set_drop_unknown_attributes(true);
    db.set_namespace(namespace);
    db.add_hook(Hook::write(Arc::new(Permissions::new()))).map_err(|e| format!("add permissions hook: {e}"))?;
    if let Some(tenant) = tenant {
        let globals: Vec<String> = GLOBAL_COLLECTIONS.iter().copied().map(str::to_owned).collect();
        db.set_shared_tables(true).set_global_collections(&globals).set_tenant(tenant);
        db.add_hook(Hook::write(Arc::new(Tenancy::default()))).map_err(|e| format!("add tenancy hook: {e}"))?;
    } else {
        db.set_shared_tables(false).set_tenant(Value::Null);
    }
    Ok(db)
}

/// A project's `database` attribute (`appwrite://database_foo?namespace=_1` or `database_foo`) as
/// `(pool_name, table_namespace, is_shared_tables)`.
fn resolve_shard_target(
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
        let shared = vec!["database_fra1_2".to_owned()];
        let mapping = HashMap::from([("database_fra1_1".to_owned(), "database_fra1_2".to_owned())]);

        assert_eq!(
            resolve_shard_target("appwrite://database_fra1_2?namespace=_1", "42", &shared, &HashMap::new()).unwrap(),
            ("database_fra1_2".to_owned(), "_1".to_owned(), true)
        );
        assert_eq!(
            resolve_shard_target("appwrite://database_fra1_1?namespace=_1", "42", &shared, &mapping).unwrap(),
            ("database_fra1_2".to_owned(), "_1".to_owned(), true)
        );
        assert_eq!(
            resolve_shard_target("", "42", &shared, &HashMap::new()).unwrap(),
            ("database_db_main".to_owned(), "_42".to_owned(), false)
        );
    }
}
