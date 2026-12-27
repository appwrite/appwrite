use appwrite_core::Result;
use appwrite_core::database::{QUERY_MAX_VALUES, documents::Attributes};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use indexmap::IndexMap;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::HashMap;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, PermissionType, Query};

const PAGE: usize = 1000;
const LIMIT_REVIEW_AUTHORS: usize = 5000;

async fn completed_reviews(db: &Database, days: i64, repository_id: &str, select: &[&str]) -> Result<Vec<Document>> {
    // Include today and the preceding whole UTC days.
    let date = Timestamp::now().add_seconds(-(days - 1) * 86_400).format();
    let since = format!("{} 00:00:00.000", &date[..10]);
    reviews_between(db, &since, None, repository_id, select).await
}

pub(crate) async fn reviews_between(
    db: &Database,
    since: &str,
    until: Option<&str>,
    repository_id: &str,
    select: &[&str],
) -> Result<Vec<Document>> {
    let mut reviews = Vec::new();
    while reviews.len() < LIMIT_REVIEW_AUTHORS {
        let limit = PAGE.min(LIMIT_REVIEW_AUTHORS - reviews.len());
        let mut queries = vec![Query::equal("status", ["completed"]), Query::greater_than_equal("$createdAt", since)];
        if let Some(end) = until {
            queries.push(Query::less_than("$createdAt", end));
        }
        if !repository_id.is_empty() {
            queries.push(Query::equal("repositoryId", [repository_id]));
        }
        queries.extend([
            Query::select(select.iter().copied()),
            Query::order_desc("$createdAt", None),
            Query::limit(limit as i64),
        ]);
        if let Some(last) = reviews.last() {
            queries.push(Query::cursor_after(last));
        }
        let page = db.find("reviews", queries, PermissionType::Read).await?;
        let done = page.len() < limit;
        reviews.extend(page);
        if done {
            break;
        }
    }
    Ok(reviews)
}

#[derive(Default, Serialize)]
struct Category {
    category: String,
    findings: usize,
    resolved: usize,
    dismissed: usize,
}

#[derive(Serialize)]
pub(crate) struct CategoryList {
    total: usize,
    categories: Vec<Category>,
}

impl CategoryList {
    pub(crate) async fn load(db: &Database, days: i64, repository_id: &str) -> Result<Self> {
        let reviews = completed_reviews(db, days, repository_id, &["$id", "$sequence", "$createdAt"]).await?;
        // PHP keeps first encounter order when both ranking keys tie.
        let mut counts = IndexMap::new();
        for chunk in reviews.chunks(QUERY_MAX_VALUES as usize) {
            for finding in posted_findings(db, chunk, QUERY_MAX_VALUES, &["category", "status"]).await? {
                let name = finding.string_or_empty("category");
                let category = counts
                    .entry(name)
                    .or_insert_with_key(|key| Category { category: key.clone(), ..Default::default() });
                category.findings += 1;
                match finding.string("status").as_deref() {
                    Some("resolved") => category.resolved += 1,
                    Some("dismissed") => category.dismissed += 1,
                    _ => {}
                }
            }
        }
        let mut categories: Vec<_> = counts.into_values().collect();
        categories.sort_by_key(|category| Reverse((category.dismissed, category.findings)));
        Ok(Self { total: categories.len(), categories })
    }
}

pub(crate) async fn posted_findings(
    db: &Database,
    chunk: &[Document],
    chunk_size: i64,
    select: &[&str],
) -> Result<Vec<Document>> {
    let ids = chunk.iter().map(|review| review.sequence_text()).collect::<Vec<_>>();
    let queries = vec![
        Query::equal("reviewInternalId", ids),
        Query::not_equal("status", "dropped"),
        Query::select(select.iter().copied()),
        Query::limit(chunk_size * LIMIT_ARRAY_PARAMS_SIZE as i64),
    ];
    Ok(db.find("reviewFindings", queries, PermissionType::Read).await?)
}

const TIERS: [&str; 6] = ["F", "D", "C", "B", "A", "S"];

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Author {
    author: String,
    pulls: usize,
    reviews: usize,
    approved: usize,
    approved_first: usize,
    findings: usize,
    critical: usize,
    major: usize,
    resolved: usize,
    dismissed: usize,
    tier: &'static str,
    last_review_at: String,
}

#[derive(Default)]
struct Performance {
    author: Author,
    tier_sum: usize,
    tier_count: usize,
}

#[derive(Serialize)]
pub(crate) struct AuthorList {
    total: usize,
    authors: Vec<Author>,
}

impl AuthorList {
    pub(crate) async fn load(db: &Database, days: i64, repository_id: &str) -> Result<Self> {
        let reviews = completed_reviews(
            db,
            days,
            repository_id,
            &[
                "$id",
                "$sequence",
                "$createdAt",
                "repositoryInternalId",
                "providerPullRequestId",
                "providerPullRequestAuthor",
                "verdict",
                "tier",
            ],
        )
        .await?;

        // Oldest first, so repeated reviews retain the first verdict and latest known author.
        let mut pulls = IndexMap::new();
        for review in reviews.iter().rev() {
            let key = (review.string_or_empty("repositoryInternalId"), review.string_or_empty("providerPullRequestId"));
            pulls.entry(key).or_insert_with(Vec::new).push(review);
        }

        let mut authors = IndexMap::<String, Performance>::new();
        let mut owner = HashMap::new();
        for pull in pulls.into_values() {
            let (Some(first), Some(latest)) = (pull.first(), pull.last()) else { continue };
            let name = pull
                .iter()
                .rev()
                .filter_map(|row| row.string("providerPullRequestAuthor"))
                .find(|name| !name.is_empty() && name != "0")
                .unwrap_or_default();
            let entry = authors.entry(name);
            let index = entry.index();
            let performance = entry.or_default();
            let author = &mut performance.author;
            author.pulls += 1;
            author.reviews += pull.len();
            author.approved += usize::from(latest.string_or_empty("verdict") == "approve");
            author.approved_first += usize::from(first.string_or_empty("verdict") == "approve");
            let tier = latest.string_or_empty("tier");
            if let Some(rank) = TIERS.iter().position(|value| *value == tier) {
                performance.tier_sum += rank;
                performance.tier_count += 1;
            }
            let date = crate::model::date(latest, "$createdAt");
            if date > author.last_review_at {
                author.last_review_at = date;
            }
            for review in pull {
                owner.insert(review.sequence_text(), index);
            }
        }

        for chunk in reviews.chunks(QUERY_MAX_VALUES as usize) {
            for finding in
                posted_findings(db, chunk, QUERY_MAX_VALUES, &["reviewInternalId", "severity", "status"]).await?
            {
                let Some(&index) = owner.get(&finding.string_or_empty("reviewInternalId")) else { continue };
                let author = &mut authors[index].author;
                author.findings += 1;
                match finding.string("severity").as_deref() {
                    Some("critical") => author.critical += 1,
                    Some("major") => author.major += 1,
                    _ => {}
                }
                match finding.string("status").as_deref() {
                    Some("resolved") => author.resolved += 1,
                    Some("dismissed") => author.dismissed += 1,
                    _ => {}
                }
            }
        }

        let mut authors: Vec<_> = authors
            .into_iter()
            .map(|(name, performance)| {
                let mut author = performance.author;
                author.author = name;
                let rounded = performance.tier_sum + performance.tier_count / 2;
                if let Some(rank) = rounded.checked_div(performance.tier_count) {
                    author.tier = TIERS[rank];
                }
                author
            })
            .collect();
        authors.sort_by_key(|author| Reverse((author.pulls, author.reviews)));
        Ok(Self { total: authors.len(), authors })
    }
}
