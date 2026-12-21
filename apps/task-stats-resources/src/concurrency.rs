//! Realtime connection concurrency sampler, ported verbatim from `Appwrite\Usage\Concurrency`.
//!
//! Samples `realtime.connections` event deltas (`projects_usage_events`) into 5-minute concurrency
//! gauge readings (`projects_usage_gauges`) over a 6-hour trailing window:
//!
//!   level(bucket) = max(0, sum(deltas in (bucket end - window, bucket end]))
//!
//! Carrying a running level forward from the previous sample ratchets upward whenever a realtime
//! worker crashes without writing close deltas; the trailing window bounds that error to one
//! window and requires no state beyond the last written gauge timestamp.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Map, Value};
use time::OffsetDateTime;
use utopia_clickhouse::{Client as ClickHouse, datetime64};

/// Metric name (`METRIC_REALTIME_CONNECTIONS`).
pub const METRIC_REALTIME_CONNECTIONS: &str = "realtime.connections";
/// Bucket size in seconds (matches `REALTIME_CONCURRENCY_INTERVAL = '5m'`).
pub const INTERVAL_SECONDS: i64 = 300;
/// Lag behind wall-clock now so in-flight deltas land first (`REALTIME_CONCURRENCY_LAG_SECONDS`).
pub const LAG_SECONDS: i64 = 300;
/// Trailing window summed for each bucket (`Concurrency::WINDOW_SECONDS`, 6h).
pub const WINDOW_SECONDS: i64 = 21_600;
/// How far back to look for the newest gauge sample when resuming (`Concurrency::MAX_CATCHUP_HOURS`).
pub const MAX_CATCHUP_HOURS: i64 = 168;
/// Row cap per cross-tenant delta page (`Concurrency::MAX_ROWS`).
pub const MAX_ROWS: usize = 50_000;
/// Gauge insert chunk size (matches `Usage::addBatch(..., $batchSize = 1000)`).
const INSERT_BATCH_SIZE: usize = 1000;
/// TTL for cached ClickHouse schema readiness checks (`Appwrite\Usage\Connection::READY_TTL_SECONDS`).
const READY_TTL: Duration = Duration::from_secs(15);
/// Sentinel tenant used to verify ClickHouse tables exist (`Connection::HEALTH_TENANT`).
const HEALTH_TENANT: &str = "__health__";
/// Starts the id of every gauge row this sampler writes. Other writers use hex ids, so the
/// resume point is read from this sampler's own rows and nothing else under the metric.
const SAMPLE_ID_PREFIX: &str = "concurrency-";

const EVENTS_TABLE: &str = "projects_usage_events";
const GAUGES_TABLE: &str = "projects_usage_gauges";
const EVENTS_DAILY_TABLE: &str = "projects_usage_events_daily";

/// One aggregated `(tenant, bucket)` delta row returned by ClickHouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaRow {
    pub tenant: String,
    pub bucket: i64,
    pub value: i64,
}

/// One concurrency gauge sample to write into `projects_usage_gauges`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GaugeSample {
    pub tenant: String,
    pub value: i64,
    pub time: i64,
}

/// Outcome of a concurrency sampling pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleOutcome {
    /// Wrote `usize` gauge rows (may be 0 when no buckets closed or no deltas landed).
    Written(usize),
    /// A single 5-minute bucket exceeded the per-page row cap; skipped without advancing.
    TruncatedBucket,
}

/// Storage abstraction so the sliding window, pagination, and readiness gate are unit-testable.
pub trait UsageStore: Send + Sync {
    /// Whether the ClickHouse usage schema is ready (`Appwrite\Usage\Connection::isReady()`).
    fn is_ready(&self) -> impl Future<Output = bool> + Send;

    /// Timestamp (UTC Unix seconds) of the most recent `realtime.connections` gauge at or after `floor`.
    fn last_sample_at(&self, floor: i64) -> impl Future<Output = Result<Option<i64>, String>> + Send;

    /// One page of `(tenant, 5m-bucket, SUM(value))` rows in `[from, to)`, ordered by `bucket ASC`,
    /// capped at `limit` rows.
    fn read_deltas_page(
        &self,
        from: i64,
        to: i64,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<DeltaRow>, String>> + Send;

    /// Writes concurrency gauge samples into `projects_usage_gauges`.
    fn write_gauges(&self, samples: &[GaugeSample]) -> impl Future<Output = Result<(), String>> + Send;
}

/// Samples every whole 5-minute bucket that has closed since the last sample.
pub async fn sample<S: UsageStore>(
    store: &S,
    now: OffsetDateTime,
    schedule_interval: u64,
    page_size: usize,
) -> Result<SampleOutcome, String> {
    let now_secs = now.unix_timestamp();

    // Stay behind the current bucket so in-flight deltas land first, and truncate to whole buckets.
    let end = (now_secs - LAG_SECONDS).div_euclid(INTERVAL_SECONDS) * INTERVAL_SECONDS;
    let catchup_floor = now_secs - MAX_CATCHUP_HOURS * 3600;
    let latest = store.last_sample_at(catchup_floor).await?;
    // The bucket after the newest sample. Other writers put rows under this metric too (Cloud's
    // deletion tombstones write a zero at the moment of the delete), so the newest row need not
    // sit on a bucket boundary: resuming at an unaligned instant would walk instants no bucket
    // starts at and write nothing, every run, from then on.
    let start = match latest {
        Some(ts) => (ts.div_euclid(INTERVAL_SECONDS) + 1) * INTERVAL_SECONDS,
        None => {
            let window = INTERVAL_SECONDS.max(i64::try_from(schedule_interval).unwrap_or(3600));
            end - window
        }
    };

    if start >= end {
        return Ok(SampleOutcome::Written(0));
    }

    // Read one window ahead of the first emitted bucket so its level is complete.
    let read_from = start - (WINDOW_SECONDS - INTERVAL_SECONDS);
    let Some(deltas) = read_deltas(store, read_from, end, page_size).await? else {
        // Matches Concurrency.php: a single bucket exceeded page_size tenants; skip without advancing.
        return Ok(SampleOutcome::TruncatedBucket);
    };

    let mut samples = Vec::new();
    for (tenant, by_bucket) in deltas {
        let buckets: Vec<i64> = by_bucket.keys().copied().collect();
        let count = buckets.len();
        let mut level: i64 = 0;
        let mut enter: usize = 0;
        let mut leave: usize = 0;

        let mut at = start;
        while at < end {
            while enter < count && buckets[enter] <= at {
                level += by_bucket[&buckets[enter]];
                enter += 1;
            }
            while leave < enter && buckets[leave] <= at - WINDOW_SECONDS {
                level -= by_bucket[&buckets[leave]];
                leave += 1;
            }
            if by_bucket.contains_key(&at) {
                samples.push(GaugeSample { tenant: tenant.clone(), value: level.max(0), time: at });
            }
            at += INTERVAL_SECONDS;
        }
    }

    if samples.is_empty() {
        return Ok(SampleOutcome::Written(0));
    }

    store.write_gauges(&samples).await?;
    Ok(SampleOutcome::Written(samples.len()))
}

/// Reads every `(tenant, bucket)` delta in `[from, to)` a page at a time, dropping and re-reading
/// any trailing bucket split across a full page. Returns `Ok(None)` if one bucket alone fills a page.
async fn read_deltas<S: UsageStore>(
    store: &S,
    from: i64,
    to: i64,
    page_size: usize,
) -> Result<Option<BTreeMap<String, BTreeMap<i64, i64>>>, String> {
    let mut deltas: BTreeMap<String, BTreeMap<i64, i64>> = BTreeMap::new();
    let mut cursor = from;

    while cursor < to {
        let rows = store.read_deltas_page(cursor, to, page_size).await?;
        let full = rows.len() >= page_size;
        let cut = if full { rows.last().map(|row| row.bucket) } else { None };

        if let Some(cut_bucket) = cut
            && cut_bucket <= cursor
        {
            return Ok(None);
        }

        for row in rows {
            if let Some(cut_bucket) = cut
                && row.bucket >= cut_bucket
            {
                break;
            }
            if row.tenant.is_empty() {
                continue;
            }
            *deltas.entry(row.tenant).or_default().entry(row.bucket).or_insert(0) += row.value;
        }

        match cut {
            Some(cut_bucket) => cursor = cut_bucket,
            None => break,
        }
    }

    Ok(Some(deltas))
}

/// Production [`UsageStore`] backed by [`utopia_clickhouse::Client`].
pub struct ClickHouseUsageStore {
    client: ClickHouse,
    check_readiness: bool,
    ready_cache: Mutex<Option<(Instant, bool)>>,
    ready_sqls: [String; 3],
    last_sample_sql: String,
    read_deltas_sql: String,
}

impl ClickHouseUsageStore {
    /// Builds a ClickHouse store. When `check_readiness` is true, `is_ready()` probes the usage
    /// tables with a 15-second cache matching `Appwrite\Usage\Connection::isReady()`. When false,
    /// `is_ready()` assumes the schema is provisioned out-of-band (`Connection::fromUsage()`).
    pub fn from_dsn(dsn: &str, check_readiness: bool) -> Result<Self, String> {
        let client = ClickHouse::from_dsn(dsn).map_err(|error| error.to_string())?;
        let db = quote_identifier(client.database());
        let ready_sqls = [
            format!("SELECT 1 FROM {db}.`{EVENTS_TABLE}` WHERE `tenant` = {{tenant:String}} LIMIT 1 FORMAT JSON"),
            format!("SELECT 1 FROM {db}.`{GAUGES_TABLE}` WHERE `tenant` = {{tenant:String}} LIMIT 1 FORMAT JSON"),
            format!("SELECT 1 FROM {db}.`{EVENTS_DAILY_TABLE}` WHERE `tenant` = {{tenant:String}} LIMIT 1 FORMAT JSON"),
        ];
        let last_sample_sql = format!(
            "SELECT `time` FROM {db}.`{GAUGES_TABLE}` \
             WHERE `metric` = {{metric:String}} AND `time` >= {{floor:DateTime64(3, 'UTC')}} \
             AND startsWith(`id`, {{prefix:String}}) \
             ORDER BY `time` DESC LIMIT 1 FORMAT JSON"
        );
        let read_deltas_sql = format!(
            "SELECT `tenant`, toStartOfInterval(`time`, INTERVAL 5 MINUTE) AS `bucket`, SUM(`value`) AS `value` \
             FROM {db}.`{EVENTS_TABLE}` \
             WHERE `metric` = {{metric:String}} AND `time` >= {{from:DateTime64(3, 'UTC')}} AND `time` < {{to:DateTime64(3, 'UTC')}} \
             GROUP BY `metric`, `bucket`, `tenant` \
             ORDER BY `bucket` ASC \
             LIMIT {{limit:UInt64}} FORMAT JSON"
        );
        Ok(Self {
            client,
            check_readiness,
            ready_cache: Mutex::new(None),
            ready_sqls,
            last_sample_sql,
            read_deltas_sql,
        })
    }
}

#[derive(Deserialize)]
struct JsonResponse<T> {
    #[serde(default = "Vec::new")]
    data: Vec<T>,
}

#[derive(Deserialize)]
struct TimeRow {
    time: String,
}

#[derive(Deserialize)]
struct ClickHouseDeltaRow {
    #[serde(default)]
    tenant: Option<String>,
    bucket: String,
    value: Value,
}

impl UsageStore for ClickHouseUsageStore {
    async fn is_ready(&self) -> bool {
        if !self.check_readiness {
            return true;
        }
        {
            let guard = self.ready_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((checked_at, ready)) = *guard
                && checked_at.elapsed() < READY_TTL
            {
                return ready;
            }
        }

        let params = vec![("tenant".to_owned(), HEALTH_TENANT.to_owned())];
        let mut ready = true;
        for sql in &self.ready_sqls {
            if self.client.select(sql, &params).await.is_err() {
                ready = false;
                break;
            }
        }

        let mut guard = self.ready_cache.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some((Instant::now(), ready));
        ready
    }

    async fn last_sample_at(&self, floor: i64) -> Result<Option<i64>, String> {
        let params = vec![
            ("metric".to_owned(), METRIC_REALTIME_CONNECTIONS.to_owned()),
            ("floor".to_owned(), datetime64(floor * 1_000)),
            ("prefix".to_owned(), SAMPLE_ID_PREFIX.to_owned()),
        ];
        let body = self
            .client
            .select(&self.last_sample_sql, &params)
            .await
            .map_err(|error| format!("ClickHouse last_sample_at failed: {error}"))?;
        let parsed: JsonResponse<TimeRow> =
            serde_json::from_slice(&body).map_err(|error| format!("invalid ClickHouse JSON: {error}"))?;
        match parsed.data.first() {
            Some(row) if !row.time.is_empty() => parse_clickhouse_datetime(&row.time).map(Some),
            _ => Ok(None),
        }
    }

    async fn read_deltas_page(&self, from: i64, to: i64, limit: usize) -> Result<Vec<DeltaRow>, String> {
        let params = vec![
            ("metric".to_owned(), METRIC_REALTIME_CONNECTIONS.to_owned()),
            ("from".to_owned(), datetime64(from * 1_000)),
            ("to".to_owned(), datetime64(to * 1_000)),
            ("limit".to_owned(), limit.to_string()),
        ];
        let body = self
            .client
            .select(&self.read_deltas_sql, &params)
            .await
            .map_err(|error| format!("ClickHouse read_deltas failed: {error}"))?;
        let parsed: JsonResponse<ClickHouseDeltaRow> =
            serde_json::from_slice(&body).map_err(|error| format!("invalid ClickHouse JSON: {error}"))?;

        let mut rows = Vec::with_capacity(parsed.data.len());
        for row in parsed.data {
            let bucket = parse_clickhouse_datetime(&row.bucket)?;
            let value = parse_json_i64(&row.value)?;
            rows.push(DeltaRow { tenant: row.tenant.unwrap_or_default(), bucket, value });
        }
        Ok(rows)
    }

    async fn write_gauges(&self, samples: &[GaugeSample]) -> Result<(), String> {
        for chunk in samples.chunks(INSERT_BATCH_SIZE) {
            let body = gauge_rows(chunk)?;
            self.client
                .insert_json_each_row(GAUGES_TABLE, body)
                .await
                .map_err(|error| format!("ClickHouse gauge insert failed: {error}"))?;
        }
        Ok(())
    }
}

/// The `JSONEachRow` body of one insert of concurrency gauge rows.
fn gauge_rows(samples: &[GaugeSample]) -> Result<Vec<u8>, String> {
    let mut body = Vec::with_capacity(samples.len() * 128);
    for sample in samples {
        let mut row = Map::with_capacity(5);
        row.insert("id".to_owned(), Value::String(format!("{SAMPLE_ID_PREFIX}{}", generate_id())));
        row.insert("metric".to_owned(), Value::String(METRIC_REALTIME_CONNECTIONS.to_owned()));
        row.insert("value".to_owned(), Value::from(sample.value));
        row.insert("time".to_owned(), Value::String(datetime64(sample.time * 1_000)));
        row.insert("tenant".to_owned(), Value::String(sample.tenant.clone()));
        serde_json::to_writer(&mut body, &row).map_err(|error| format!("JSON encode failed: {error}"))?;
        body.push(b'\n');
    }
    Ok(body)
}

fn quote_identifier(identifier: &str) -> String {
    format!("`{}`", identifier.replace('`', "``"))
}

/// Parses ClickHouse `YYYY-MM-DD HH:MM:SS[.fff]` or RFC 3339 `YYYY-MM-DDTHH:MM:SS[.fff]Z` as UTC Unix seconds.
pub fn parse_clickhouse_datetime(raw: &str) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.len() < 19 {
        return Err(format!("invalid ClickHouse datetime: '{trimmed}'"));
    }
    let bytes = trimmed.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b' ' && bytes[10] != b'T')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return Err(format!("invalid ClickHouse datetime: '{trimmed}'"));
    }
    let year: i32 = trimmed[0..4].parse().map_err(|_| format!("invalid year in '{trimmed}'"))?;
    let month: u8 = trimmed[5..7].parse().map_err(|_| format!("invalid month in '{trimmed}'"))?;
    let day: u8 = trimmed[8..10].parse().map_err(|_| format!("invalid day in '{trimmed}'"))?;
    let hour: u8 = trimmed[11..13].parse().map_err(|_| format!("invalid hour in '{trimmed}'"))?;
    let minute: u8 = trimmed[14..16].parse().map_err(|_| format!("invalid minute in '{trimmed}'"))?;
    let second: u8 = trimmed[17..19].parse().map_err(|_| format!("invalid second in '{trimmed}'"))?;
    let month = time::Month::try_from(month).map_err(|_| format!("invalid month {month} in '{trimmed}'"))?;
    let date = time::Date::from_calendar_date(year, month, day)
        .map_err(|error| format!("invalid date in '{trimmed}': {error}"))?;
    let clock =
        time::Time::from_hms(hour, minute, second).map_err(|error| format!("invalid time in '{trimmed}': {error}"))?;
    Ok(OffsetDateTime::new_utc(date, clock).unix_timestamp())
}

fn parse_json_i64(value: &Value) -> Result<i64, String> {
    match value {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .ok_or_else(|| format!("numeric value out of i64 range: {n}")),
        Value::String(s) => s.trim().parse::<i64>().map_err(|error| format!("invalid integer '{s}': {error}")),
        other => Err(format!("expected integer or string for SUM(value), got {other}")),
    }
}

/// 20-char unique row ID matching `Utopia\Usage\Adapter\ClickHouse::generateId()`.
fn generate_id() -> String {
    let mut bytes = [0_u8; 10];
    let _ = getrandom::fill(&mut bytes);
    let mut out = String::with_capacity(20);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use time::OffsetDateTime;

    use super::{
        ClickHouseDeltaRow, DeltaRow, GaugeSample, INTERVAL_SECONDS, JsonResponse, LAG_SECONDS, SAMPLE_ID_PREFIX,
        SampleOutcome, UsageStore, WINDOW_SECONDS, gauge_rows, parse_clickhouse_datetime, parse_json_i64, sample,
    };

    struct FakeUsage {
        latest: Option<i64>,
        deltas: Vec<DeltaRow>,
        written: Mutex<Vec<GaugeSample>>,
        pages_requested: Mutex<Vec<(i64, i64, usize)>>,
    }

    impl FakeUsage {
        fn new(latest: Option<i64>, deltas: Vec<DeltaRow>) -> Self {
            Self { latest, deltas, written: Mutex::default(), pages_requested: Mutex::default() }
        }
    }

    impl UsageStore for FakeUsage {
        async fn is_ready(&self) -> bool {
            true
        }

        async fn last_sample_at(&self, _floor: i64) -> Result<Option<i64>, String> {
            Ok(self.latest)
        }

        async fn read_deltas_page(&self, from: i64, to: i64, limit: usize) -> Result<Vec<DeltaRow>, String> {
            self.pages_requested.lock().unwrap().push((from, to, limit));
            let mut page: Vec<DeltaRow> =
                self.deltas.iter().filter(|row| row.bucket >= from && row.bucket < to).cloned().collect();
            page.sort_by_key(|row| row.bucket);
            page.truncate(limit);
            Ok(page)
        }

        async fn write_gauges(&self, samples: &[GaugeSample]) -> Result<(), String> {
            self.written.lock().unwrap().extend_from_slice(samples);
            Ok(())
        }
    }

    #[tokio::test]
    async fn sliding_window_samples_and_expires_orphaned_opens() {
        let end = 1_765_480_800_i64;
        let now = OffsetDateTime::from_unix_timestamp(end + LAG_SECONDS + 42).unwrap();
        let start = end - 3 * INTERVAL_SECONDS;
        let latest = Some(start - INTERVAL_SECONDS);

        let store = FakeUsage::new(
            latest,
            vec![
                DeltaRow { tenant: "42".into(), bucket: start - WINDOW_SECONDS + INTERVAL_SECONDS, value: 10 },
                DeltaRow { tenant: "42".into(), bucket: start, value: 5 },
                DeltaRow { tenant: "42".into(), bucket: start + INTERVAL_SECONDS, value: -8 },
                DeltaRow { tenant: "42".into(), bucket: start + 2 * INTERVAL_SECONDS, value: 0 },
                DeltaRow { tenant: String::new(), bucket: start, value: 99 },
            ],
        );

        let outcome = sample(&store, now, 3600, 50_000).await.unwrap();
        assert_eq!(outcome, SampleOutcome::Written(3));
        let gauges = store.written.lock().unwrap().clone();
        assert_eq!(
            gauges,
            vec![
                GaugeSample { tenant: "42".into(), value: 15, time: start },
                GaugeSample { tenant: "42".into(), value: 0, time: start + INTERVAL_SECONDS },
                GaugeSample { tenant: "42".into(), value: 0, time: start + 2 * INTERVAL_SECONDS },
            ]
        );
    }

    #[tokio::test]
    async fn resumes_on_a_bucket_after_an_unaligned_newest_row() {
        let end = 1_765_480_800_i64;
        let now = OffsetDateTime::from_unix_timestamp(end + LAG_SECONDS).unwrap();
        // A deletion tombstone 137 seconds into a bucket is the newest row under the metric.
        let tombstone = end - 3 * INTERVAL_SECONDS + 137;
        let store = FakeUsage::new(
            Some(tombstone),
            vec![
                DeltaRow { tenant: "42".into(), bucket: end - 2 * INTERVAL_SECONDS, value: 3 },
                DeltaRow { tenant: "42".into(), bucket: end - INTERVAL_SECONDS, value: -1 },
            ],
        );

        let outcome = sample(&store, now, 3600, 50_000).await.unwrap();
        assert_eq!(outcome, SampleOutcome::Written(2));
        assert_eq!(
            store.written.lock().unwrap().clone(),
            vec![
                GaugeSample { tenant: "42".into(), value: 3, time: end - 2 * INTERVAL_SECONDS },
                GaugeSample { tenant: "42".into(), value: 2, time: end - INTERVAL_SECONDS },
            ]
        );
    }

    #[test]
    fn written_rows_carry_an_id_no_hex_id_starts_with() {
        let body = gauge_rows(&[
            GaugeSample { tenant: "42".into(), value: 3, time: 1_765_480_800 },
            GaugeSample { tenant: "7".into(), value: 0, time: 1_765_480_800 },
        ])
        .unwrap();
        let ids: Vec<String> = body
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice::<serde_json::Value>(line).unwrap()["id"].as_str().unwrap().to_owned())
            .collect();

        assert_eq!(ids.len(), 2);
        assert!(ids.iter().all(|id| id.starts_with(SAMPLE_ID_PREFIX)), "{ids:?}");
        assert_ne!(ids[0], ids[1]);
        // Other writers' ids are hex, so none of them can start with the prefix.
        assert!(!SAMPLE_ID_PREFIX.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[tokio::test]
    async fn paginates_and_re_reads_split_trailing_bucket() {
        let end = 1_765_480_800_i64;
        let now = OffsetDateTime::from_unix_timestamp(end + LAG_SECONDS).unwrap();
        let start = end - 2 * INTERVAL_SECONDS;
        let latest = Some(start - INTERVAL_SECONDS);

        let store = FakeUsage::new(
            latest,
            vec![
                DeltaRow { tenant: "1".into(), bucket: start, value: 2 },
                DeltaRow { tenant: "2".into(), bucket: start, value: 3 },
                DeltaRow { tenant: "1".into(), bucket: start + INTERVAL_SECONDS, value: 4 },
                DeltaRow { tenant: "2".into(), bucket: start + INTERVAL_SECONDS, value: 5 },
            ],
        );

        let outcome = sample(&store, now, 3600, 3).await.unwrap();
        assert_eq!(outcome, SampleOutcome::Written(4));
        assert_eq!(store.pages_requested.lock().unwrap().len(), 2);
        let gauges = store.written.lock().unwrap().clone();
        assert_eq!(
            gauges,
            vec![
                GaugeSample { tenant: "1".into(), value: 2, time: start },
                GaugeSample { tenant: "1".into(), value: 6, time: start + INTERVAL_SECONDS },
                GaugeSample { tenant: "2".into(), value: 3, time: start },
                GaugeSample { tenant: "2".into(), value: 8, time: start + INTERVAL_SECONDS },
            ]
        );
    }

    #[tokio::test]
    async fn aborts_cleanly_when_single_bucket_fills_page() {
        let end = 1_765_480_800_i64;
        let now = OffsetDateTime::from_unix_timestamp(end + LAG_SECONDS).unwrap();
        let start = end - INTERVAL_SECONDS;
        let store = FakeUsage::new(
            Some(start - INTERVAL_SECONDS),
            vec![
                DeltaRow { tenant: "1".into(), bucket: start, value: 1 },
                DeltaRow { tenant: "2".into(), bucket: start, value: 1 },
            ],
        );
        let outcome = sample(&store, now, 3600, 2).await.unwrap();
        assert_eq!(outcome, SampleOutcome::TruncatedBucket);
        assert!(store.written.lock().unwrap().is_empty());
    }

    #[test]
    fn parses_clickhouse_datetimes_int_or_string_sums_and_null_tenants() {
        assert_eq!(parse_clickhouse_datetime("2025-12-11 19:20:00.123").unwrap(), 1_765_480_800);
        assert_eq!(parse_clickhouse_datetime("2025-12-11 19:20:00").unwrap(), 1_765_480_800);
        assert_eq!(parse_json_i64(&serde_json::json!("42")).unwrap(), 42);
        assert_eq!(parse_json_i64(&serde_json::json!("-7")).unwrap(), -7);
        assert_eq!(parse_json_i64(&serde_json::json!(15)).unwrap(), 15);

        let body = br#"{"data":[{"tenant":null,"bucket":"2025-12-11 19:20:00","value":"5"},{"tenant":"42","bucket":"2025-12-11 19:20:00","value":3}]}"#;
        let parsed: JsonResponse<ClickHouseDeltaRow> = serde_json::from_slice(body).unwrap();
        assert_eq!(parsed.data.len(), 2);
        assert_eq!(parsed.data[0].tenant, None);
        assert_eq!(parsed.data[1].tenant.as_deref(), Some("42"));
    }
}
