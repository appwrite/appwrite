//! Issues: one `errorIssues` row per fingerprint. ClickHouse holds the exact counts; the row keeps
//! a copy for lists to filter and sort by, written at most once a minute per issue.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use appwrite_errors::event::Message;
use appwrite_errors::fingerprint::{Fingerprint, GROUPING_VERSION};
use serde_json::Value as Json;
use utopia_clickhouse::Client as ClickHouse;
use utopia_database::value::{Array, Value, to_text};
use utopia_database::{Database, Document, Kind, Query, id};

use crate::releases::{self, Release, clip};

const COLLECTION: &str = "errorIssues";
const HOURLY: &str = "errors_issue_hourly";
const COUNTED: Duration = Duration::from_secs(60);
const CACHED: usize = 10_000;
const TITLE: usize = 512;
/// `errorIssues.environments` holds strings of this many characters.
const ENVIRONMENT: usize = 64;
const ENVIRONMENTS: usize = 50;

/// What a stored event changes on its issue.
#[derive(Debug, Clone)]
pub struct Seen {
    pub issue: String,
    pub release: String,
    pub environment: String,
}

/// The issues this worker has seen, by fingerprint, and when it last wrote each one's counts.
#[derive(Default)]
pub struct Issues {
    ids: RefCell<HashMap<(String, String), String>>,
    counted: RefCell<HashMap<(String, String), Instant>>,
}

impl Issues {
    /// The ID of the issue the event belongs to, created when it is the first of its fingerprint.
    pub async fn resolve(
        &self,
        db: &Database,
        message: &Message,
        fingerprint: &Fingerprint,
        release: &Release,
    ) -> utopia_database::Result<String> {
        let key = (message.project.sequence.clone(), fingerprint.hash.clone());
        if let Some(id) = self.ids.borrow().get(&key) {
            return Ok(id.clone());
        }
        let found = find(db, &fingerprint.hash).await?;
        let issue = if found.is_empty() {
            // Two workers can create the same issue: the unique fingerprint keeps one.
            match db.create_document(COLLECTION, new_issue(message, fingerprint, release)?).await {
                Err(error) if error.is_a(Kind::Duplicate) => find(db, &fingerprint.hash).await?,
                result => result?,
            }
        } else {
            found
        };
        let merged = issue.get("mergedInto").map(to_text).unwrap_or_default();
        let id = if merged.is_empty() { issue.id().to_owned() } else { merged };

        let mut ids = self.ids.borrow_mut();
        if ids.len() >= CACHED {
            ids.clear();
        }
        ids.insert(key, id.clone());
        Ok(id)
    }

    /// Writes what `seen`, the stored events of one project in arrival order, change on their
    /// issues: counts from ClickHouse, the latest release and environments, and a regression.
    pub async fn update(
        &self,
        db: &Database,
        clickhouse: &ClickHouse,
        project: &str,
        seen: &[Seen],
    ) -> Result<(), String> {
        let mut latest: BTreeMap<&str, Vec<&Seen>> = BTreeMap::new();
        for event in seen {
            latest.entry(event.issue.as_str()).or_default().push(event);
        }
        let due: Vec<&str> = {
            let counted = self.counted.borrow();
            let now = Instant::now();
            latest
                .keys()
                .copied()
                .filter(|issue| {
                    counted.get(&(project.to_owned(), (*issue).to_owned())).is_none_or(|at| now - *at >= COUNTED)
                })
                .collect()
        };
        let counts = if due.is_empty() { HashMap::new() } else { counts(clickhouse, project, &due).await? };

        for (issue, events) in latest {
            let row = db.get_document(COLLECTION, issue, Vec::new(), false).await.map_err(|e| e.to_string())?;
            if row.is_empty() {
                continue;
            }
            let mut changes = Document::empty();
            if let Some((events, users, last_seen)) = counts.get(issue) {
                changes
                    .put("count", (*events).into())
                    .put("userCount", (*users).into())
                    .put("lastSeen", last_seen.as_str().into());
            }
            let last = events.last().expect("grouped from at least one event");
            let release = last.release.clone();
            if !release.is_empty() && row.get("lastRelease").map(to_text) != Some(release.clone()) {
                changes.put("lastRelease", release.as_str().into());
            }
            let mut environments: Vec<Value> = match row.get("environments") {
                Some(Value::Array(list)) => list.values().cloned().collect(),
                _ => Vec::new(),
            };
            let before = environments.len();
            for event in &events {
                let environment = clip(&event.environment, ENVIRONMENT);
                if !environment.is_empty()
                    && environments.len() < ENVIRONMENTS
                    && !environments.iter().any(|known| to_text(known) == environment)
                {
                    environments.push(environment.as_str().into());
                }
            }
            if environments.len() > before {
                changes.put("environments", Array::from_list(environments).into());
            }
            if row.get("status").map(to_text).as_deref() == Some("resolved") && regressed(db, &row, &release).await? {
                changes
                    .put("status", "unresolved".into())
                    .put("substatus", "regressed".into())
                    .put("resolvedAt", Value::Null)
                    .put("resolvedInRelease", "".into());
            }
            if changes.is_empty() {
                continue;
            }
            db.update_document(COLLECTION, issue, changes).await.map_err(|e| e.to_string())?;
        }
        // Marked only once written, so the retry of a failed update counts again.
        let mut counted = self.counted.borrow_mut();
        if counted.len() >= CACHED {
            counted.retain(|_, at| at.elapsed() < COUNTED);
        }
        let now = Instant::now();
        counted.extend(due.iter().map(|issue| ((project.to_owned(), (*issue).to_owned()), now)));
        Ok(())
    }
}

async fn find(db: &Database, fingerprint: &str) -> utopia_database::Result<Document> {
    db.find_one(COLLECTION, vec![Query::equal("fingerprint", [fingerprint])]).await
}

fn new_issue(message: &Message, fingerprint: &Fingerprint, release: &Release) -> utopia_database::Result<Document> {
    let event = &message.event;
    let raised = event.exception.last();
    let kind = raised.map_or("", |exception| exception.kind.as_str());
    let value =
        raised.map(|exception| exception.value.as_str()).filter(|value| !value.is_empty()).unwrap_or(&event.message);
    let title = match (kind, value) {
        ("", "") => "Error".to_owned(),
        ("", value) => value.to_owned(),
        (kind, "") => kind.to_owned(),
        (kind, value) => format!("{kind}: {value}"),
    };
    let title = clip(title.trim(), TITLE);
    let culprit = clip(&event.culprit, TITLE);
    let level = serde_json::to_value(event.level).ok().and_then(|level| level.as_str().map(str::to_owned));
    let environments: Vec<Value> = Some(clip(&release.environment, ENVIRONMENT))
        .filter(|e| !e.is_empty())
        .map(|e| e.as_str().into())
        .into_iter()
        .collect();
    Document::from_pairs([
        ("$id", id::unique()?.as_str().into()),
        ("fingerprint", fingerprint.hash.as_str().into()),
        ("fingerprintParts", Json::from(fingerprint.parts.clone()).to_string().as_str().into()),
        ("groupingVersion", GROUPING_VERSION.into()),
        ("title", title.as_str().into()),
        ("culprit", culprit.as_str().into()),
        ("level", level.unwrap_or_default().as_str().into()),
        ("platform", event.platform.as_str().into()),
        ("status", "unresolved".into()),
        ("substatus", "new".into()),
        ("resourceType", event.resource_type.as_str().into()),
        ("resourceId", event.resource_id.as_str().into()),
        ("count", 0.into()),
        ("userCount", 0.into()),
        ("firstSeen", event.timestamp.as_str().into()),
        ("lastSeen", event.timestamp.as_str().into()),
        ("firstRelease", release.version.as_str().into()),
        ("lastRelease", release.version.as_str().into()),
        ("environments", Array::from_list(environments).into()),
        ("search", format!("{title} {culprit}").trim().into()),
    ])
}

/// Whether an event of `release` reopens the resolved `issue`: only a build no older than the
/// one it was resolved in does. Without a release on either side, any event does.
async fn regressed(db: &Database, issue: &Document, release: &str) -> Result<bool, String> {
    let resolved_in = issue.get("resolvedInRelease").map(to_text).unwrap_or_default();
    if resolved_in.is_empty() || release.is_empty() {
        return Ok(true);
    }
    let ordinal = async |version: &str| releases::ordinal_of(db, version).await.map_err(|e| e.to_string());
    Ok(match (ordinal(release).await?, ordinal(&resolved_in).await?) {
        (Some(event), Some(resolved)) => event >= resolved,
        _ => true,
    })
}

/// Each issue's events, users and latest event, from the hourly rollup.
async fn counts(
    clickhouse: &ClickHouse,
    project: &str,
    issues: &[&str],
) -> Result<HashMap<String, (i64, i64, String)>, String> {
    let sql = format!(
        "SELECT issueId, sum(events) AS events, uniqMerge(users) AS users, toString(max(lastSeen)) AS lastSeen \
         FROM {HOURLY} WHERE projectId = {{project:String}} AND issueId IN {{issues:Array(String)}} \
         GROUP BY issueId FORMAT JSONEachRow"
    );
    let list: Vec<String> =
        issues.iter().map(|issue| format!("'{}'", issue.replace('\\', "\\\\").replace('\'', "\\'"))).collect();
    let params = [("project".to_owned(), project.to_owned()), ("issues".to_owned(), format!("[{}]", list.join(",")))];
    let body = clickhouse.select(&sql, &params).await.map_err(|e| e.to_string())?;
    let number =
        |value: &Json| value.as_i64().or_else(|| value.as_str().and_then(|text| text.parse().ok())).unwrap_or(0);
    let mut out = HashMap::new();
    for line in String::from_utf8_lossy(&body).lines().filter(|line| !line.trim().is_empty()) {
        let row: Json = serde_json::from_str(line).map_err(|e| format!("counts: {e}"))?;
        let issue = row["issueId"].as_str().unwrap_or_default().to_owned();
        out.insert(
            issue,
            (number(&row["events"]), number(&row["users"]), row["lastSeen"].as_str().unwrap_or_default().to_owned()),
        );
    }
    Ok(out)
}
