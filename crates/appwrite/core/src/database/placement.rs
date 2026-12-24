//! `Appwrite\Platform\Modules\Databases\Pool`: the database server a new DocumentsDB or VectorsDB
//! database lives on.

use utopia_system::env_or;

use super::Project;
use crate::config::{Config, ProductDatabases};
use crate::{Error, Result};

/// `Pool::dsn()` of `product`, for a new database of `project`.
pub fn place(config: &Config, product: &ProductDatabases, project: &Project) -> Result<String> {
    let shared = |pool: &str| product.shared_tables.iter().any(|name| name == pool);
    let mut pools: Vec<String> = if project.region == "default" {
        product.databases.iter().map(|database| format!("{}_{}", product.name, database.name)).collect()
    } else {
        product.keys.iter().filter(|key| key.contains(&project.region)).cloned().collect()
    };
    let selected = if !product.preferred.is_empty() && pools.contains(&product.preferred) {
        product.preferred.clone()
    } else {
        if !project.database.is_empty() && project.database != "0" && !product.shared_tables.is_empty() {
            let host = utopia_dsn::Dsn::parse(&project.database).map(|dsn| dsn.host().to_owned());
            let host = host.unwrap_or_else(|_| project.database.clone());
            let shares = config.shared_tables.contains(&host);
            pools.retain(|pool| shared(pool) == shares);
        }
        if pools.is_empty() {
            return Err(Error::internal(format!(
                "No {} database pool available for the current shared-tables mode",
                product.name
            )));
        }
        let index = getrandom::u64().unwrap_or_default() % pools.len() as u64;
        pools.swap_remove(index as usize)
    };
    let selected = if shared(&selected) {
        let namespace = env_or("_APP_DATABASE_SHARED_NAMESPACE", "");
        let namespace = if namespace.is_empty() { String::new() } else { format!("&namespace={namespace}") };
        format!("appwrite://{selected}?database=appwrite{namespace}")
    } else {
        selected
    };
    Ok(if utopia_dsn::Dsn::parse(&selected).is_ok() { selected } else { format!("{}://{selected}", product.scheme) })
}
