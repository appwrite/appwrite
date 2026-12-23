//! Whether a delivery's repository is linked to a project of this region.

use std::collections::HashSet;

use appwrite_core::Result;
use appwrite_core::config::Config;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project::{self, Project};
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_dsn::Dsn;

use crate::event::{Delivery, Need};

const PAGE: usize = 100;

/// What makes a project this region's.
pub struct Region<'a> {
    name: &'a str,
    /// The project databases, as a project's `database` names them.
    pools: HashSet<String>,
}

impl<'a> Region<'a> {
    /// `None` when the configuration names no project database: the first is the console's, and
    /// with no other every project would look like another region's.
    pub fn new(config: &'a Config) -> Option<Self> {
        let pools: HashSet<String> =
            config.databases.iter().skip(1).map(|database| format!("database_{}", database.name)).collect();
        if pools.is_empty() { None } else { Some(Self { name: &config.region, pools }) }
    }

    /// `isProjectInCurrentRegion()` compares the database alone. The project's own region counts
    /// here too, so a database this process has no name for still reaches PHP.
    fn holds(&self, project: &Project) -> bool {
        let dsn = Dsn::parse(&project.database);
        let pool = dsn.as_ref().map_or(project.database.as_str(), |dsn| dsn.host());
        project.region == self.name || self.pools.contains(pool)
    }
}

/// Whether PHP has something to do here for `delivery`.
pub async fn needs_work(db: &Database, region: &Region<'_>, delivery: &Delivery) -> Result<bool> {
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
            if is_here(db, region, &repository.string_or_empty("projectId")).await? {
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

/// A deleted project is in no region.
async fn is_here(db: &Database, region: &Region<'_>, project_id: &str) -> Result<bool> {
    if project_id.is_empty() {
        return Ok(false);
    }
    Ok(project::load(db, project_id).await?.is_some_and(|project| region.holds(&project)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use utopia_cache::{Cache, Memory};
    use utopia_database::adapter::sql::{Engine, Sql, driver};
    use utopia_database::value::list;
    use utopia_database::{Attribute, Collection};

    use super::*;

    /// A console database with one function of project `p1` linked to repository 10.
    async fn linked(database: &str, region: &str, pull_requests: &[&str]) -> Database {
        let adapter = Sql::connect(Engine::Sqlite, driver::Config::memory()).await.unwrap();
        let db = Database::new(Arc::new(adapter), Arc::new(Cache::from_dyn(Arc::new(Memory::new()))));
        db.set_database("appwrite");
        db.set_namespace("_console");
        db.create(None).await.unwrap();
        for (collection, id, fields) in [
            ("projects", "p1", vec![("database", database), ("region", region)]),
            ("installations", "i1", vec![("provider", "github"), ("providerInstallationId", "20")]),
            (
                "repositories",
                "r1",
                vec![
                    ("providerRepositoryId", "10"),
                    ("resourceType", "function"),
                    ("installationId", "i1"),
                    ("projectId", "p1"),
                ],
            ),
        ] {
            let mut attributes: Vec<_> = fields.iter().map(|(key, _)| Attribute::string(*key, 255)).collect();
            let mut document = Document::default();
            document.put("$id", id.into());
            for (key, value) in fields {
                document.put(key, value.into());
            }
            if collection == "repositories" {
                attributes.push(Attribute::string("providerPullRequestIds", 128).array(true));
                document.put("providerPullRequestIds", list(pull_requests.iter().map(|id| (*id).into())));
            }
            let schema =
                Collection::create(collection, collection, attributes, vec![], None, true, Default::default()).unwrap();
            db.create_collection(schema).await.unwrap();
            db.authorization().skip(db.create_document(collection, document)).await.unwrap();
        }
        db
    }

    fn region() -> Region<'static> {
        Region { name: "fra", pools: HashSet::from(["database_db_main".to_owned()]) }
    }

    /// A database missing from the configuration must cost a hand-over to PHP, not a build.
    #[utopia_async::test]
    async fn a_linked_project_of_this_region_on_an_unconfigured_database_needs_work() {
        let db = linked("database_db_new", "fra", &[]).await;
        let push = br#"{
            "ref": "refs/heads/main",
            "repository": {"id": 10, "html_url": "https://github.com/appwrite/appwrite"},
            "installation": {"id": 20}
        }"#;
        let delivery = Delivery::parse("push", push).unwrap();

        assert!(needs_work(&db, &region(), &delivery).await.unwrap());
    }

    /// Every region takes a closed external pull request off the rows that list it, so the shadow
    /// comparison, which runs after PHP did, cannot show this one.
    #[utopia_async::test]
    async fn a_closed_external_pull_request_needs_work_where_a_row_lists_it() {
        let closed = br#"{
            "action": "closed",
            "number": 7,
            "pull_request": {
                "head": {"ref": "fix", "sha": "abc", "user": {"login": "contributor"}},
                "base": {"user": {"login": "appwrite"}}
            },
            "repository": {"id": 10, "html_url": "https://github.com/appwrite/appwrite"},
            "installation": {"id": 20}
        }"#;
        let delivery = Delivery::parse("pull_request", closed).unwrap();

        for (listed, expected) in [(["7"], true), (["8"], false)] {
            let db = linked("database_db_other", "nyc", &listed).await;
            assert_eq!(needs_work(&db, &region(), &delivery).await.unwrap(), expected);
        }
    }
}
