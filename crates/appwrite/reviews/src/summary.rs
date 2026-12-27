use crate::report::{posted_findings, reviews_between};
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use indexmap::IndexMap;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::HashMap;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document};

const DAY: i64 = 86_400;
const CHUNK: usize = 50;
const FIELDS: &[&str] = &[
    "$id",
    "$sequence",
    "$createdAt",
    "repositoryId",
    "repositoryInternalId",
    "providerRepositoryOwner",
    "providerRepositoryName",
    "providerPullRequestId",
    "verdict",
    "completedAt",
];

#[derive(Default, Serialize)]
struct Findings {
    findings: usize,
    critical: usize,
    major: usize,
    minor: usize,
    info: usize,
    resolved: usize,
    dismissed: usize,
}

impl Findings {
    fn add(&mut self, other: &Self) {
        self.findings += other.findings;
        self.critical += other.critical;
        self.major += other.major;
        self.minor += other.minor;
        self.info += other.info;
        self.resolved += other.resolved;
        self.dismissed += other.dismissed;
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    pulls: usize,
    reviews: usize,
    approved: usize,
    approved_first: usize,
}

#[derive(Default, Serialize)]
struct Period {
    start: String,
    end: String,
    #[serde(flatten)]
    totals: Totals,
    #[serde(flatten)]
    findings: Findings,
    duration: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date: String,
    reviews: usize,
    approved: usize,
    changes_requested: usize,
    commented: usize,
    #[serde(flatten)]
    findings: Findings,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    repository_id: String,
    provider_repository_owner: String,
    provider_repository_name: String,
    #[serde(flatten)]
    totals: Totals,
    findings: usize,
    critical: usize,
    major: usize,
    resolved: usize,
    dismissed: usize,
    last_review_at: String,
}

#[derive(Serialize)]
pub(crate) struct Summary {
    periods: [Period; 2],
    days: Vec<Day>,
    repositories: Vec<Repository>,
}

fn milliseconds(at: Timestamp) -> Option<i64> {
    let formatted = at.format();
    Some(at.unix() * 1000 + formatted.rsplit_once('.')?.1.parse::<i64>().ok()?)
}

fn duration(review: &Document) -> Option<i64> {
    let queued = milliseconds(Timestamp::of(review.get("$createdAt"))?)?;
    let completed = milliseconds(Timestamp::of(review.get("completedAt"))?)?;
    (completed >= queued).then_some(completed - queued)
}

fn median(mut values: Vec<i64>) -> i64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let middle = values.len() / 2;
    (values[(values.len() - 1) / 2] + values[middle] + 1) / 2
}

// Reviews arrive oldest first. Preserve the initial verdict while replacing the latest.
#[derive(Default)]
struct Pulls(HashMap<(String, String), (bool, bool)>);

impl Pulls {
    fn record(&mut self, repository: String, review: &Document) {
        let approved = review.string_or_empty("verdict") == "approve";
        let key = (repository, review.string_or_empty("providerPullRequestId"));
        self.0.entry(key).and_modify(|(_, latest)| *latest = approved).or_insert((approved, approved));
    }

    fn finish(self, totals: &mut Totals) {
        totals.pulls = self.0.len();
        for (first, latest) in self.0.into_values() {
            totals.approved_first += usize::from(first);
            totals.approved += usize::from(latest);
        }
    }
}

fn period(reviews: &[Document], counts: &HashMap<String, Findings>, start: &str, end: &str) -> Period {
    let mut result = Period { start: start.to_owned(), end: end.to_owned(), ..Default::default() };
    let mut pulls = Pulls::default();
    let mut durations = Vec::new();
    for review in reviews.iter().rev() {
        pulls.record(review.string_or_empty("repositoryInternalId"), review);
        if let Some(count) = counts.get(&review.sequence_text()) {
            result.findings.add(count);
        }
        durations.extend(duration(review));
    }
    result.totals.reviews = reviews.len();
    pulls.finish(&mut result.totals);
    result.duration = median(durations);
    result
}

impl Summary {
    pub(crate) async fn load(db: &Database, range: i64, repository_id: &str) -> Result<Self> {
        let now = Timestamp::now();
        let start = now.add_seconds(-(range - 1) * DAY);
        let previous = start.add_seconds(-range * DAY);
        let midnight = |at: Timestamp| format!("{} 00:00:00.000", &at.format()[..10]);
        let since = midnight(start);
        let before = midnight(previous);
        let mut reviews = reviews_between(db, &since, None, repository_id, FIELDS).await?;
        let split = reviews.len();
        reviews.extend(reviews_between(db, &before, Some(&since), repository_id, FIELDS).await?);
        let (current, prior) = reviews.split_at(split);

        let mut counts = HashMap::<String, Findings>::new();
        for chunk in reviews.chunks(CHUNK) {
            for finding in posted_findings(db, chunk, CHUNK as i64, &["reviewInternalId", "severity", "status"]).await?
            {
                let count = counts.entry(finding.string_or_empty("reviewInternalId")).or_default();
                count.findings += 1;
                match finding.string("severity").as_deref() {
                    Some("critical") => count.critical += 1,
                    Some("major") => count.major += 1,
                    Some("minor") => count.minor += 1,
                    Some("info") => count.info += 1,
                    _ => {}
                }
                match finding.string("status").as_deref() {
                    Some("resolved") => count.resolved += 1,
                    Some("dismissed") => count.dismissed += 1,
                    _ => {}
                }
            }
        }

        let date = |at: Timestamp| format!("{}T00:00:00.000+00:00", &at.format()[..10]);
        let periods = [
            period(current, &counts, &date(start), &now.format_tz()),
            period(prior, &counts, &date(previous), &date(start)),
        ];
        let mut days: Vec<_> = (0..range)
            .map(|offset| Day { date: date(start.add_seconds(offset * DAY)), ..Default::default() })
            .collect();
        let mut repositories = IndexMap::<String, (Repository, Pulls)>::new();
        for review in current.iter().rev() {
            let findings = counts.get(&review.sequence_text());
            if let Some(created) = Timestamp::of(review.get("$createdAt")) {
                let offset = created.unix().div_euclid(DAY) - start.unix().div_euclid(DAY);
                if let Some(day) = days.get_mut(offset as usize) {
                    day.reviews += 1;
                    match review.string("verdict").as_deref() {
                        Some("approve") => day.approved += 1,
                        Some("request_changes") => day.changes_requested += 1,
                        Some("comment") => day.commented += 1,
                        _ => {}
                    }
                    if let Some(count) = findings {
                        day.findings.add(count);
                    }
                }
            }
            let (repo, pulls) = repositories.entry(review.string_or_empty("repositoryId")).or_default();
            pulls.record(String::new(), review);
            repo.totals.reviews += 1;
            for (key, dest) in [
                ("providerRepositoryOwner", &mut repo.provider_repository_owner),
                ("providerRepositoryName", &mut repo.provider_repository_name),
            ] {
                if let Some(value) = review.string(key).filter(|s| !s.is_empty() && s != "0") {
                    *dest = value;
                }
            }
            if let Some(count) = findings {
                repo.findings += count.findings;
                repo.critical += count.critical;
                repo.major += count.major;
                repo.resolved += count.resolved;
                repo.dismissed += count.dismissed;
            }
            let created = crate::model::date(review, "$createdAt");
            if created > repo.last_review_at {
                repo.last_review_at = created;
            }
        }
        let mut repositories: Vec<_> = repositories
            .into_iter()
            .map(|(id, (mut repo, pulls))| {
                repo.repository_id = id;
                pulls.finish(&mut repo.totals);
                repo
            })
            .collect();
        repositories.sort_by_key(|repo| Reverse((repo.totals.pulls, repo.totals.reviews)));
        Ok(Self { periods, days, repositories })
    }
}
