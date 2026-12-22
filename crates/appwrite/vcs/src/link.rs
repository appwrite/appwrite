//! Whether a delivery's repository is linked to a project of this region.

use std::collections::HashSet;

use appwrite_core::Result;
use appwrite_core::config::DatabaseDsn;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project;
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_dsn::Dsn;

use crate::event::{Delivery, Need};

const PAGE: usize = 100;

/// The region's project databases, as a project's `database` names them. The first configured
/// database is the console's; with no other, the region's are unknown and this is empty.
pub fn pools(databases: &[DatabaseDsn]) -> HashSet<String> {
    databases.iter().skip(1).map(|database| format!("database_{}", database.name)).collect()
}

/// Whether PHP has something to do here for `delivery`.
pub async fn needs_work(db: &Database, pools: &HashSet<String>, delivery: &Delivery) -> Result<bool> {
    let (types, external) = match &delivery.need {
        Need::Nothing => return Ok(false),
        Need::Work => return Ok(true),
        Need::Linked(types) => (Some(*types), None),
        Need::Closed { external } => (None, external.as_deref()),
    };
    let authorization = db.authorization();

    let mut cursor: Option<Document> = None;
    loop {
        let mut queries = vec![Query::equal("providerRepositoryId", [delivery.repository.as_str()])];
        if let Some(types) = types {
            queries.push(Query::equal("resourceType", types));
        }
        queries.push(Query::limit(PAGE as i64));
        if let Some(last) = &cursor {
            queries.push(Query::cursor_after(last));
        }
        let mut page = authorization.skip(db.find("repositories", queries, PermissionType::Read)).await?;

        let installations = installations(db, &page, &delivery.installation).await?;
        for repository in &page {
            if !installations.contains(&repository.string_or_empty("installationId")) {
                continue;
            }
            if external.is_some_and(|number| repository.strings("providerPullRequestIds").iter().any(|id| id == number))
            {
                return Ok(true);
            }
            if is_here(db, pools, &repository.string_or_empty("projectId")).await? {
                return Ok(true);
            }
        }

        if page.len() < PAGE {
            return Ok(false);
        }
        cursor = page.pop();
    }
}

/// The installations of `repositories` that are the delivery's: a project may have linked the
/// repository through another one.
async fn installations(db: &Database, repositories: &[Document], provider_id: &str) -> Result<HashSet<String>> {
    let ids: HashSet<String> =
        repositories.iter().map(|row| row.string_or_empty("installationId")).filter(|id| !id.is_empty()).collect();
    if ids.is_empty() {
        return Ok(ids);
    }
    let limit = ids.len() as i64;
    let queries = vec![
        Query::equal("$id", ids.into_iter().collect::<Vec<_>>()),
        Query::equal("provider", ["github"]),
        Query::equal("providerInstallationId", [provider_id]),
        Query::limit(limit),
    ];
    let found = db.authorization().skip(db.find("installations", queries, PermissionType::Read)).await?;
    Ok(found.iter().map(|installation| installation.id().to_owned()).collect())
}

/// `isProjectInCurrentRegion()`; a deleted project is nowhere.
async fn is_here(db: &Database, pools: &HashSet<String>, project_id: &str) -> Result<bool> {
    if project_id.is_empty() {
        return Ok(false);
    }
    let Some(project) = project::load(db, project_id).await? else { return Ok(false) };
    Ok(match Dsn::parse(&project.database) {
        Ok(dsn) => pools.contains(dsn.host()),
        Err(_) => pools.contains(&project.database),
    })
}
