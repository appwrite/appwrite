//! Measurements for CE usage monitors. Metric series and scope come from the
//! same registry as the PHP worker, including sums and database engines.

use appwrite_core::database::documents::Attributes;
use appwrite_core::{Error, Result};
use serde::Deserialize;
use serde_json::Value as Json;
use utopia_clickhouse::Client;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Value};

const DAY: i64 = 86_400;
const GAUGE_MAX_AGE: i64 = DAY;
const EVENTS: &str = "projects_usage_events";
const EVENTS_DAILY: &str = "projects_usage_events_daily";
const GAUGES: &str = "projects_usage_gauges";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Counter,
    Gauge,
    Growth,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Series {
    metric: Option<String>,
    #[serde(default)]
    engines: bool,
    resource_type: Option<String>,
    id: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Scope {
    Sum { sum: Vec<Series> },
    Single(Series),
    Unscoped(Vec<Series>),
}

impl Scope {
    fn series(&self) -> &[Series] {
        match self {
            Self::Sum { sum } => sum,
            Self::Single(series) => std::slice::from_ref(series),
            Self::Unscoped(series) => series,
        }
    }
}

pub struct Meter {
    client: Client,
    registry: Json,
    lag: i64,
}

impl Meter {
    pub fn new(client: Client, registry: Json, lag: i64) -> Self {
        Self { client, registry, lag: lag.max(0) }
    }

    pub async fn measure(
        &self,
        database: &Database,
        monitor: &Document,
        tenant: &str,
        at: Timestamp,
    ) -> Result<Option<f64>> {
        if tenant.is_empty() {
            return Err(Error::internal("Tenant cannot be empty in shared-tables mode"));
        }
        let metric = monitor.string_or_empty("metric");
        let resource = monitor.string_or_empty("resourceType");
        let definition = self.registry["metrics"]
            .get(&metric)
            .ok_or_else(|| Error::internal(format!("Metric '{metric}' cannot be measured.")))?;
        let kind: Kind = serde_json::from_value(definition["kind"].clone())
            .map_err(|_| Error::internal(format!("Metric '{metric}' has no kind this meter reads.")))?;
        let scope: Scope = serde_json::from_value(definition["resources"][&resource].clone()).map_err(|_| {
            Error::internal(format!("Metric '{metric}' is not recorded for resource type '{resource}'."))
        })?;
        let engine = self.engine(database, monitor, &resource).await?;
        let end = at.add_seconds(-self.lag);
        let window = match monitor.get("window") {
            Some(Value::Int(seconds)) => (*seconds).max(0),
            _ => 0,
        };
        let start = end.add_seconds(-window);
        let closed = match kind {
            Kind::Counter => closed_days(start, end, Timestamp::now()),
            _ => None,
        };
        let mut total = 0.0;
        let mut recorded = false;

        let unscoped = Series::default();
        let series = scope.series();
        let series = if series.is_empty() { std::slice::from_ref(&unscoped) } else { series };
        for series in series {
            let metric = series.metric.as_deref().unwrap_or(&metric);
            for name in self.names(metric, series, &engine) {
                let mut parameters = vec![
                    ("tenant".to_owned(), tenant.to_owned()),
                    ("metric".to_owned(), name),
                    ("start".to_owned(), start.format()),
                    ("end".to_owned(), end.format()),
                ];
                let mut filter = String::new();
                if let Some(resource_type) = &series.resource_type {
                    filter.push_str(" AND resourceType = {resourceType:String}");
                    parameters.push(("resourceType".to_owned(), resource_type.clone()));
                }
                if let Some(attribute) = &series.id {
                    if attribute != "resourceId" {
                        return Err(Error::internal(format!("Unsupported alert scope field '{attribute}'")));
                    }
                    filter.push_str(" AND resourceId = {resourceId:String}");
                    parameters.push(("resourceId".to_owned(), monitor.string_or_empty(attribute)));
                }

                match kind {
                    Kind::Counter => {
                        let sql = counter_query(start, end, closed, &filter, &mut parameters);
                        if let Some(value) = self.scalar(&sql, &parameters).await? {
                            total += value.max(0.0);
                            recorded = true;
                        } else {
                            // A zero-valued daily group can disappear in a SummingMergeTree merge.
                            // Check raw history up to the window end so that still reads as zero.
                            let sql = format!(
                                "SELECT 1 FROM {EVENTS} WHERE tenant = {{tenant:String}} AND metric = {{metric:String}}
                                 AND time < {{end:DateTime64(3, 'UTC')}}{filter} LIMIT 1 FORMAT JSONCompactEachRow"
                            );
                            recorded |= self.scalar(&sql, &parameters).await?.is_some();
                        }
                    }
                    Kind::Gauge | Kind::Growth => {
                        parameters.push(("oldest".to_owned(), end.add_seconds(-GAUGE_MAX_AGE).format()));
                        let sql = format!(
                            "SELECT argMaxOrNull(value, time) FROM {GAUGES} WHERE tenant = {{tenant:String}}
                             AND metric = {{metric:String}} AND time <= {{end:DateTime64(3)}}
                             AND time >= {{oldest:DateTime64(3)}}{filter} FORMAT JSONCompactEachRow"
                        );
                        if let Some(value) = self.scalar(&sql, &parameters).await? {
                            total += value.max(0.0);
                            recorded = true;
                            if matches!(kind, Kind::Growth) {
                                let sql = format!(
                                    "SELECT argMaxOrNull(value, time) FROM {GAUGES} WHERE tenant = {{tenant:String}}
                                     AND metric = {{metric:String}} AND time < {{start:DateTime64(3)}}
                                     {filter} FORMAT JSONCompactEachRow"
                                );
                                total -= self.scalar(&sql, &parameters).await?.unwrap_or_default().max(0.0);
                            }
                        }
                    }
                }
            }
        }
        Ok(recorded.then(|| total.max(0.0)))
    }

    async fn engine(&self, database: &Database, monitor: &Document, resource: &str) -> Result<String> {
        let config = &self.registry["resources"][resource];
        let (Some(collection), Some(engine)) = (config["collection"].as_str(), config["engine"].as_str()) else {
            return Ok(String::new());
        };
        let resource = database
            .authorization()
            .skip(database.get_document(collection, &monitor.string_or_empty("resourceId"), Vec::new(), false))
            .await?;
        Ok(resource.string_or_empty(engine))
    }

    fn names(&self, metric: &str, series: &Series, engine: &str) -> Vec<String> {
        if !series.engines {
            return vec![metric.to_owned()];
        }
        let engines = self.registry["engines"].as_array().into_iter().flatten().filter_map(Json::as_str);
        if series.id.is_some() {
            return vec![if engines.into_iter().any(|name| name == engine) {
                format!("{engine}.{metric}")
            } else {
                metric.to_owned()
            }];
        }
        std::iter::once(metric.to_owned()).chain(engines.map(|name| format!("{name}.{metric}"))).collect()
    }

    async fn scalar(&self, sql: &str, parameters: &[(String, String)]) -> Result<Option<f64>> {
        let body = self.client.select(sql, parameters).await.map_err(|error| Error::internal(error.to_string()))?;
        if body.is_empty() {
            return Ok(None);
        }
        let values: Vec<Json> = serde_json::from_slice(&body).map_err(|error| Error::internal(error.to_string()))?;
        match values.first() {
            None | Some(Json::Null) => Ok(None),
            Some(value) => value
                .as_f64()
                .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
                .map(Some)
                .ok_or_else(|| Error::internal("Invalid usage aggregate value")),
        }
    }
}

/// Complete UTC days in the half-open counter window, excluding the running day.
fn closed_days(start: Timestamp, end: Timestamp, now: Timestamp) -> Option<(Timestamp, Timestamp)> {
    let midnight = |at: Timestamp| Timestamp::parse(at.format().split_once(' ')?.0);
    let mut first = midnight(start)?;
    if start.format() != first.format() {
        first = first.add_seconds(DAY);
    }
    let last = midnight(end)?.min(midnight(now)?);
    (first < last).then_some((first, last))
}

fn counter_query(
    start: Timestamp,
    end: Timestamp,
    closed: Option<(Timestamp, Timestamp)>,
    filter: &str,
    parameters: &mut Vec<(String, String)>,
) -> String {
    let sum = |table, from, to| {
        format!(
            "SELECT sumOrNull(value) AS total FROM {table} WHERE tenant = {{tenant:String}}
             AND metric = {{metric:String}} AND time >= {{{from}:DateTime64(3, 'UTC')}}
             AND time < {{{to}:DateTime64(3, 'UTC')}}{filter}"
        )
    };
    let Some((first, last)) = closed else {
        return format!("{} FORMAT JSONCompactEachRow", sum(EVENTS, "start", "end"));
    };
    parameters.push(("closedStart".to_owned(), first.format()));
    parameters.push(("closedEnd".to_owned(), last.format()));
    let daily = sum(EVENTS_DAILY, "closedStart", "closedEnd");
    let mut branches = vec![daily];
    if start.format() != first.format() {
        branches.push(sum(EVENTS, "start", "closedStart"));
    }
    if last.format() != end.format() {
        branches.push(sum(EVENTS, "closedEnd", "end"));
    }
    if branches.len() == 1 {
        return format!("{} FORMAT JSONCompactEachRow", branches[0]);
    }
    format!("SELECT sumOrNull(total) FROM ({}) FORMAT JSONCompactEachRow", branches.join(" UNION ALL "))
}
