//! Releases: one `errorReleases` row per version and environment, made from the first event that
//! names it. A function's or a site's release is its deployment.

use std::cell::RefCell;
use std::collections::HashMap;

use appwrite_errors::event::Event;
use utopia_database::datetime::Timestamp;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Kind, Query, id};

const COLLECTION: &str = "errorReleases";
/// `errorReleases.version` and `errorIssues.firstRelease`/`lastRelease` hold this many characters.
pub const VERSION: usize = 128;
const CACHED: usize = 10_000;

/// What an event's release resolves to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Release {
    /// `errorReleases.version`: the event's release, cut to fit.
    pub version: String,
    pub environment: String,
    pub deployment_id: String,
}

/// The releases this worker has seen, so a version costs one lookup per process.
#[derive(Default)]
pub struct Releases {
    seen: RefCell<HashMap<(String, String, String), Release>>,
}

impl Releases {
    /// The event's release, created when it is new. `project` is the project's sequence.
    pub async fn resolve(&self, db: &Database, project: &str, event: &Event) -> utopia_database::Result<Release> {
        let version = clip(&event.release, VERSION);
        if version.is_empty() {
            return Ok(Release { environment: event.environment.clone(), ..Release::default() });
        }
        let key = (project.to_owned(), version.clone(), event.environment.clone());
        if let Some(release) = self.seen.borrow().get(&key) {
            return Ok(release.clone());
        }

        let deployment = if matches!(event.resource_type.as_str(), "function" | "functions" | "site" | "sites") {
            db.get_document("deployments", &version, Vec::new(), false).await?
        } else {
            Document::empty()
        };
        let text = |key: &str| deployment.get(key).map(to_text).unwrap_or_default();
        let environment = match (event.environment.as_str(), text("providerBranch")) {
            ("", branch) if !branch.is_empty() => branch,
            ("", _) if !deployment.is_empty() => "production".to_owned(),
            (environment, _) => environment.to_owned(),
        };
        let release = Release {
            version,
            environment,
            deployment_id: if deployment.is_empty() { String::new() } else { deployment.id().to_owned() },
        };

        let queries = vec![
            Query::equal("version", [release.version.as_str()]),
            Query::equal("environment", [release.environment.as_str()]),
        ];
        if db.find_one(COLLECTION, queries).await?.is_empty() {
            // The ordinal orders releases: when their deployment was made, or when their first event came.
            let released = deployment.created_at().and_then(Timestamp::parse).unwrap_or_else(Timestamp::now);
            let row = Document::from_pairs([
                ("$id", id::unique()?.as_str().into()),
                ("version", release.version.as_str().into()),
                ("environment", release.environment.as_str().into()),
                ("deploymentId", release.deployment_id.as_str().into()),
                ("commit", text("providerCommitHash").as_str().into()),
                ("dateReleased", released.into()),
                ("ordinal", released.unix().into()),
                ("status", "active".into()),
                ("search", format!("{} {}", release.version, release.environment).trim().into()),
            ])?;
            match db.create_document(COLLECTION, row).await {
                Err(error) if error.is_a(Kind::Duplicate) => {}
                result => {
                    result?;
                }
            }
        }

        let mut seen = self.seen.borrow_mut();
        if seen.len() >= CACHED {
            seen.clear();
        }
        seen.insert(key, release.clone());
        Ok(release)
    }
}

/// The ordinal of `version` in any environment, `None` when it has no release.
pub async fn ordinal_of(db: &Database, version: &str) -> utopia_database::Result<Option<i64>> {
    let release = db.find_one(COLLECTION, vec![Query::equal("version", [clip(version, VERSION).as_str()])]).await?;
    Ok((!release.is_empty()).then(|| release.get("ordinal").map(to_text).and_then(|o| o.parse().ok()).unwrap_or(0)))
}

pub fn clip(text: &str, chars: usize) -> String {
    text.char_indices().nth(chars).map_or(text, |(at, _)| &text[..at]).to_owned()
}
