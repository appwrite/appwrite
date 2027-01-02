//! Whether a delivery's repository is linked to a project of this region.

use std::collections::HashSet;

use appwrite_core::Result;
use appwrite_core::config::Config;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project::{self, Project};
use utopia_database::{Database, Document, Operator, PermissionType, Query};
use utopia_dsn::Dsn;

use crate::event::{Delivery, Need};
use crate::unported::Unported;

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

pub enum Work {
    Nothing,
    HandOver(Unported),
    Close { number: String, repositories: Vec<String> },
}

impl Work {
    pub fn reason(&self) -> Option<Unported> {
        match self {
            Self::HandOver(reason) => Some(*reason),
            _ => None,
        }
    }

    /// Remove only this number so concurrent changes to the other entries survive.
    pub async fn apply(self, db: &Database) -> Result<()> {
        if let Self::Close { number, repositories } = self {
            for id in repositories {
                let change =
                    Document::from_pairs([("providerPullRequestIds", Operator::array_remove(number.as_str()).into())])?;
                db.authorization().skip(db.update_document("repositories", &id, change)).await?;
            }
        }
        Ok(())
    }
}

/// Decide before forwarding. PHP can still take the whole delivery if a lookup fails.
pub async fn work(db: &Database, region: &Region<'_>, delivery: &Delivery) -> Result<Work> {
    let (types, external) = match &delivery.need {
        Need::Nothing => return Ok(Work::Nothing),
        Need::Work => return Ok(Work::HandOver(Unported::Work)),
        Need::Linked(types) => (Some(*types), None),
        Need::Closed { external } => (None, external.as_deref()),
    };
    let mut repositories = Vec::new();
    let mut matched = 0;
    let authorization = db.authorization();

    let mut cursor: Option<Document> = None;
    loop {
        let mut queries = vec![Query::equal("providerRepositoryId", [delivery.repository.as_str()])];
        if let Some(types) = types {
            queries.push(Query::equal("resourceType", types));
        }
        if external.is_some() {
            queries.push(Query::order_desc("$createdAt", None));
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
            if let Some(number) = external {
                // PHP takes the newest 100 matches across all regions, including unlisted rows.
                matched += 1;
                if repository.strings("providerPullRequestIds").iter().any(|id| id == number) {
                    repositories.push(repository.id().to_owned());
                }
                if matched == PAGE {
                    break;
                }
            } else if is_here(db, region, &repository.string_or_empty("projectId")).await? {
                return Ok(Work::HandOver(Unported::Work));
            }
        }

        if matched == PAGE || page.len() < PAGE {
            break;
        }
        cursor = page.pop();
    }
    Ok(match external {
        Some(number) if !repositories.is_empty() => Work::Close { number: number.to_owned(), repositories },
        _ => Work::Nothing,
    })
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

        assert_eq!(work(&db, &region(), &delivery).await.unwrap().reason(), Some(Unported::Work));
    }

    /// The project is in another region. Only its matching installation should be touched.
    #[utopia_async::test]
    async fn a_closed_external_pull_request_is_removed_once() {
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

        let db = linked("database_db_other", "nyc", &["7", "8", "17", "7"]).await;
        let mut other = Delivery::parse("pull_request", closed).unwrap();
        other.installation = "21".into();
        assert!(matches!(work(&db, &region(), &other).await.unwrap(), Work::Nothing));

        let cleanup = work(&db, &region(), &delivery).await.unwrap();
        assert!(matches!(cleanup, Work::Close { .. }));
        // A second pull request was allowed between lookup and cleanup.
        let change =
            Document::from_pairs([("providerPullRequestIds", list(["7", "8", "17", "7", "9"].map(Into::into)))])
                .unwrap();
        db.authorization().skip(db.update_document("repositories", "r1", change)).await.unwrap();
        cleanup.apply(&db).await.unwrap();
        let row = db.authorization().skip(db.get_document("repositories", "r1", vec![], false)).await.unwrap();
        assert_eq!(row.strings("providerPullRequestIds"), ["8", "17", "9"]);
        assert!(matches!(work(&db, &region(), &delivery).await.unwrap(), Work::Nothing));

        // Only the newest 100 matches are eligible for cleanup.
        for index in 0..=100 {
            let repository = Document::from_pairs([
                ("$id", format!("repo{index}").as_str().into()),
                ("providerRepositoryId", "10".into()),
                ("installationId", "i1".into()),
                ("providerPullRequestIds", list(["7".into()])),
            ])
            .unwrap();
            db.authorization().skip(db.create_document("repositories", repository)).await.unwrap();
        }
        let Work::Close { repositories, .. } = work(&db, &region(), &delivery).await.unwrap() else {
            panic!("expected cleanup");
        };
        assert_eq!(repositories.len(), 100);
        assert!(!repositories.iter().any(|id| id == "repo0"));
    }
}
