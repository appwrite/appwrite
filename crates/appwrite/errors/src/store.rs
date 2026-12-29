//! Reads of `errors_events` and its hourly rollup `errors_issue_hourly`, whose schema
//! `Appwrite\Errors\Adapter\ClickHouse` creates. Rows carry the project's `$sequence` as
//! `projectId`; every value is a bound parameter.

use std::collections::HashMap;

use appwrite_core::{Error, Result};
use serde_json::Value as Json;
use utopia_clickhouse::Client;
use utopia_database::datetime::Timestamp;

use crate::model::{self, Event, Metric, Tag, TagValue};

/// The columns of an event the API shows.
const EVENT: &str = "`eventId`, `issueId`, `timestamp`, `level`, `type`, `value`, `culprit`, `transaction`, \
    `handled`, `mechanism`, `platform`, `sdk`, `sdkVersion`, `environment`, `release`, `deploymentId`, \
    `resourceType`, `resourceId`, `executionId`, `userId`, `userEmail`, `ip`, `country`, `os`, `osVersion`, \
    `browser`, `browserVersion`, `device`, `appVersion`, `tags`, `exception`, `breadcrumbs`, `request`, \
    `contexts`, `extra`";

/// The most tags, or values of one tag, a facet lists.
const FACETS: u32 = 100;

pub struct Store<'a> {
    client: &'a Client,
    project: &'a str,
}

impl<'a> Store<'a> {
    pub fn new(client: &'a Client, project: &'a str) -> Self {
        Self { client, project }
    }

    /// A `FORMAT JSON` answer of `sql`, with `projectId` bound to the project.
    async fn select(&self, sql: &str, params: &[(&str, String)]) -> Result<Json> {
        let mut bound = vec![("projectId".to_owned(), self.project.to_owned())];
        bound.extend(params.iter().map(|(name, value)| ((*name).to_owned(), value.clone())));
        let body = self
            .client
            .select(sql, &bound)
            .await
            .map_err(|e| Error::internal(format!("ClickHouse errors query failed: {e}")))?;
        serde_json::from_slice(&body).map_err(|e| Error::internal(format!("ClickHouse errors answer is not JSON: {e}")))
    }

    async fn rows(&self, sql: &str, params: &[(&str, String)]) -> Result<Vec<Json>> {
        Ok(match self.select(sql, params).await?.get_mut("data").map(Json::take) {
            Some(Json::Array(rows)) => rows,
            _ => Vec::new(),
        })
    }

    /// The issue's events, newest first.
    pub async fn events(&self, issue: &str, limit: usize, offset: usize) -> Result<Vec<Event>> {
        let sql = format!(
            "SELECT {EVENT} FROM `errors_events` WHERE `projectId` = {{projectId:String}} AND `issueId` = {{issueId:String}} \
             ORDER BY `timestamp` DESC, `eventId` DESC LIMIT {{limit:UInt64}} OFFSET {{offset:UInt64}} FORMAT JSON"
        );
        let params = [("issueId", issue.to_owned()), ("limit", limit.to_string()), ("offset", offset.to_string())];
        Ok(self.rows(&sql, &params).await?.iter().map(Event::from).collect())
    }

    pub async fn count_events(&self, issue: &str) -> Result<i64> {
        let sql = "SELECT count() AS `total` FROM `errors_events` WHERE `projectId` = {projectId:String} \
                   AND `issueId` = {issueId:String} FORMAT JSON";
        let rows = self.rows(sql, &[("issueId", issue.to_owned())]).await?;
        Ok(rows.first().map_or(0, |row| model::number(row, "total")))
    }

    pub async fn event(&self, issue: &str, event: &str) -> Result<Option<Event>> {
        let sql = format!(
            "SELECT {EVENT} FROM `errors_events` WHERE `projectId` = {{projectId:String}} AND `issueId` = {{issueId:String}} \
             AND `eventId` = {{eventId:String}} LIMIT 1 FORMAT JSON"
        );
        let params = [("issueId", issue.to_owned()), ("eventId", event.to_owned())];
        Ok(self.rows(&sql, &params).await?.first().map(Event::from))
    }

    /// The issue's tag keys by how many events carry them, and how many keys there are.
    pub async fn tags(&self, issue: &str) -> Result<(Vec<Tag>, i64)> {
        let sql = "SELECT arrayJoin(mapKeys(`tags`)) AS `key`, count() AS `total` FROM `errors_events` \
                   WHERE `projectId` = {projectId:String} AND `issueId` = {issueId:String} \
                   GROUP BY `key` ORDER BY `total` DESC, `key` LIMIT {limit:UInt32} FORMAT JSON";
        let answer = self.select(sql, &[("issueId", issue.to_owned()), ("limit", FACETS.to_string())]).await?;
        let tags: Vec<Tag> = data(&answer)
            .iter()
            .map(|row| Tag { key: model::column(row, "key"), total: model::number(row, "total") })
            .collect();
        let total = before_limit(&answer, tags.len());
        Ok((tags, total))
    }

    /// The values of the issue's tag `key` by how many events carry them, and how many values there are.
    pub async fn tag(&self, issue: &str, key: &str) -> Result<(Vec<TagValue>, i64)> {
        let sql = "SELECT `tags`[{key:String}] AS `value`, count() AS `count`, min(`timestamp`) AS `firstSeen`, \
                   max(`timestamp`) AS `lastSeen` FROM `errors_events` WHERE `projectId` = {projectId:String} \
                   AND `issueId` = {issueId:String} AND mapContains(`tags`, {key:String}) \
                   GROUP BY `value` ORDER BY `count` DESC, `value` LIMIT {limit:UInt32} FORMAT JSON";
        let params = [("issueId", issue.to_owned()), ("key", key.to_owned()), ("limit", FACETS.to_string())];
        let answer = self.select(sql, &params).await?;
        let values: Vec<TagValue> = data(&answer)
            .iter()
            .map(|row| TagValue {
                value: model::column(row, "value"),
                count: model::number(row, "count"),
                first_seen: model::time(row, "firstSeen"),
                last_seen: model::time(row, "lastSeen"),
            })
            .collect();
        let total = before_limit(&answer, values.len());
        Ok((values, total))
    }

    /// Events per `step` seconds since `since`, of one issue or of all: `(bucket start, events)`.
    pub async fn usage(&self, issue: Option<&str>, since: &str, step: i64) -> Result<Vec<(String, i64)>> {
        let filter = if issue.is_some() { " AND `issueId` = {issueId:String}" } else { "" };
        let sql = format!(
            "SELECT toString(toStartOfInterval(`hour`, toIntervalSecond({{step:UInt32}}))) AS `date`, sum(`events`) AS `value` \
             FROM `errors_issue_hourly` WHERE `projectId` = {{projectId:String}} AND `hour` >= parseDateTimeBestEffort({{since:String}}){filter} \
             GROUP BY `date` ORDER BY `date` FORMAT JSON"
        );
        let mut params = vec![("step", step.to_string()), ("since", since.to_owned())];
        if let Some(issue) = issue {
            params.push(("issueId", issue.to_owned()));
        }
        Ok(self
            .rows(&sql, &params)
            .await?
            .iter()
            .map(|row| (model::column(row, "date"), model::number(row, "value")))
            .collect())
    }

    /// The issues seen in `environment`, most recently seen first, up to `limit`.
    pub async fn issues_in(&self, environment: &str, limit: usize) -> Result<Vec<String>> {
        let sql = "SELECT `issueId` FROM `errors_issue_hourly` WHERE `projectId` = {projectId:String} \
                   AND `environment` = {environment:String} GROUP BY `issueId` ORDER BY max(`lastSeen`) DESC \
                   LIMIT {limit:UInt64} FORMAT JSON";
        let params = [("environment", environment.to_owned()), ("limit", limit.to_string())];
        Ok(self.rows(sql, &params).await?.iter().map(|row| model::column(row, "issueId")).collect())
    }
}

fn data(answer: &Json) -> &[Json] {
    answer.get("data").and_then(Json::as_array).map_or(&[], Vec::as_slice)
}

/// How many rows a `LIMIT`ed answer had before the limit, at least the `returned` ones.
fn before_limit(answer: &Json, returned: usize) -> i64 {
    let returned = i64::try_from(returned).unwrap_or(i64::MAX);
    model::number(answer, "rows_before_limit_at_least").max(returned)
}

/// The `buckets` buckets of `step` seconds from the one starting at `first` (Unix seconds), with a
/// zero for each one `rows` has no value for.
pub fn series(rows: Vec<(String, i64)>, first: i64, buckets: i64, step: i64) -> Vec<Metric> {
    let values: HashMap<i64, i64> =
        rows.into_iter().filter_map(|(date, value)| Timestamp::parse(&date).map(|at| (at.unix(), value))).collect();
    (0..buckets)
        .filter_map(|bucket| {
            let start = first + bucket * step;
            let at = Timestamp::parse(&format!("@{start}"))?;
            Some(Metric { value: values.get(&start).copied().unwrap_or(0), date: at.format_tz() })
        })
        .collect()
}
