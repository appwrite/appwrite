//! Schedule source matching `Appwrite\Schedule\Source\Alerts` + `Appwrite\Schedule\Source\Escalations`.
//!
//! Reads monitor schedules (`resourceType = 'monitor'`) and escalating alert timers
//! (`resourceType = 'escalation'`) from `<platform_namespace>_schedules`. Monitor rows are
//! resolved in pages of 1,000 through a pluggable [`IntervalResolver`] and phased deterministically
//! by `crc32(resourceId) mod interval` seconds; escalation rows fire once via `At::new(...).catch_up()`.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use utopia_schedule::{At, BoxError, Entry, Interval, Made, Row, Shifted, Source};

use crate::db::{ScheduleRow, ScheduleStore};
use utopia_database::datetime::Timestamp;

/// Matches `SCHEDULE_RESOURCE_TYPE_MONITOR` in `app/init/constants.php`.
pub const RESOURCE_TYPE_MONITOR: &str = "monitor";
/// Matches `SCHEDULE_RESOURCE_TYPE_ESCALATION` in `app/init/constants.php`.
pub const RESOURCE_TYPE_ESCALATION: &str = "escalation";
/// Page size passed to [`IntervalResolver::resolve`], matching `Source\Alerts::PAGE`.
pub const INTERVAL_PAGE_SIZE: usize = 1000;

/// Extension point for resolving monitor evaluation intervals per page of schedules.
///
/// Mirrors PHP's `ScheduleAlerts::intervals(array $schedules, Database $dbForPlatform): array`:
/// returns a map of schedule document ID (`ScheduleRow::id` / `_uid`) to interval in seconds.
/// A schedule omitted from the map is marked inactive so the scheduler drops it.
pub trait IntervalResolver: Send + Sync {
    /// Resolves evaluation intervals (in seconds) for one page of monitor schedules.
    fn resolve(&self, page: &[ScheduleRow]) -> impl Future<Output = Result<HashMap<String, u64>, String>> + Send;
}

/// Standard Appwrite resolver: assigns the configured `_APP_ALERTS_INTERVAL` to every monitor.
#[derive(Debug, Clone, Copy)]
pub struct FixedIntervalResolver {
    interval: u64,
}

impl FixedIntervalResolver {
    /// Creates a resolver returning `interval.max(1)` seconds for every monitor schedule.
    pub fn new(interval: u64) -> Self {
        Self { interval: interval.max(1) }
    }
}

impl IntervalResolver for FixedIntervalResolver {
    async fn resolve(&self, page: &[ScheduleRow]) -> Result<HashMap<String, u64>, String> {
        let mut out = HashMap::with_capacity(page.len());
        for schedule in page {
            out.insert(schedule.id.clone(), self.interval);
        }
        Ok(out)
    }
}

/// Occurrence payload handed to dispatch for either a monitor evaluation or an escalation step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertPayload {
    /// Monitor ID (`resourceId` when `resourceType == "monitor"`, empty for escalations).
    pub monitor_id: String,
    /// Alert ID (`resourceId` when `resourceType == "escalation"`, empty for monitors).
    pub alert_id: String,
    /// Project ID (`projectId`, empty for monitors without a project).
    pub project_id: String,
    /// Project internal sequence (`projectInternalId`, empty when `project_id` is empty).
    pub project_sequence: String,
}

/// Data attached to a reconciled [`Row`] until [`Source::make`] builds its trigger and payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertRowData {
    /// A recurring monitor evaluation schedule with its resolved interval (seconds).
    Monitor {
        /// Underlying schedule row.
        row: ScheduleRow,
        /// Resolved interval in seconds (0 if omitted by the resolver).
        interval: u64,
    },
    /// A one-shot escalating alert timer.
    Escalation(ScheduleRow),
}

/// Combined schedule source for monitor evaluations and alert escalations.
pub struct AlertsSource<S, R> {
    store: Arc<S>,
    resolver: R,
    region: String,
}

impl<S, R> AlertsSource<S, R> {
    /// Creates a new alerts schedule source for `region`.
    pub fn new(store: Arc<S>, resolver: R, region: impl Into<String>) -> Self {
        Self { store, resolver, region: region.into() }
    }
}

impl<S, R> AlertsSource<S, R>
where
    S: ScheduleStore,
    R: IntervalResolver,
{
    async fn monitor_rows(&self, raw: Vec<ScheduleRow>) -> Result<Vec<Row<AlertRowData>>, BoxError> {
        let mut out = Vec::with_capacity(raw.len());
        for chunk in raw.chunks(INTERVAL_PAGE_SIZE) {
            let intervals = self.resolver.resolve(chunk).await.map_err(BoxError::from)?;
            for schedule in chunk {
                let interval = intervals.get(&schedule.id).copied();
                let version = match interval {
                    Some(secs) => format!("{}:{secs}", schedule.resource_updated_at),
                    None => format!("{}:", schedule.resource_updated_at),
                };
                let active_from = Timestamp::parse(&schedule.resource_updated_at).map(Into::into);
                let active = schedule.active && interval.is_some();
                out.push(Row {
                    id: schedule.sequence.clone(),
                    version,
                    data: AlertRowData::Monitor { row: schedule.clone(), interval: interval.unwrap_or(0) },
                    active,
                    active_from,
                });
            }
        }
        Ok(out)
    }

    fn escalation_rows(raw: Vec<ScheduleRow>) -> Vec<Row<AlertRowData>> {
        raw.into_iter()
            .map(|schedule| {
                let active = schedule.active && !schedule.schedule.is_empty();
                let active_from = Timestamp::parse(&schedule.resource_updated_at).map(Into::into);
                Row {
                    id: schedule.sequence.clone(),
                    version: schedule.resource_updated_at.clone(),
                    data: AlertRowData::Escalation(schedule),
                    active,
                    active_from,
                }
            })
            .collect()
    }
}

impl<S, R> Source for AlertsSource<S, R>
where
    S: ScheduleStore,
    R: IntervalResolver,
{
    type Data = AlertRowData;
    type Loaded = ();
    type Payload = AlertPayload;

    async fn snapshot(&self) -> Result<Vec<Row<Self::Data>>, BoxError> {
        let monitors = self.store.list_active(&self.region, RESOURCE_TYPE_MONITOR).await.map_err(BoxError::from)?;
        let mut rows = self.monitor_rows(monitors).await?;
        let escalations =
            self.store.list_active(&self.region, RESOURCE_TYPE_ESCALATION).await.map_err(BoxError::from)?;
        rows.extend(Self::escalation_rows(escalations));
        Ok(rows)
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        let monitors =
            self.store.list_since(&self.region, RESOURCE_TYPE_MONITOR, moment).await.map_err(BoxError::from)?;
        let mut rows = self.monitor_rows(monitors).await?;
        let escalations =
            self.store.list_since(&self.region, RESOURCE_TYPE_ESCALATION, moment).await.map_err(BoxError::from)?;
        rows.extend(Self::escalation_rows(escalations));
        Ok(Some(rows))
    }

    /// Reads nothing: listing already resolved each monitor's interval, which is part of its version.
    async fn load(&self, _: &[&Row<Self::Data>]) -> Result<(), BoxError> {
        Ok(())
    }

    fn make(&self, row: &Row<Self::Data>, _: &()) -> Result<Made<Self::Payload>, BoxError> {
        match &row.data {
            AlertRowData::Monitor { row: schedule, interval } => {
                let interval = (*interval).max(1);
                let offset = u64::from(crc32_ieee(schedule.resource_id.as_bytes())) % interval;
                let trigger =
                    Shifted::later(Interval::new(Duration::from_secs(interval))?, Duration::from_secs(offset));
                let project_sequence =
                    if schedule.project_id.is_empty() { String::new() } else { schedule.project_internal_id.clone() };
                Ok(Entry::new(
                    trigger,
                    AlertPayload {
                        monitor_id: schedule.resource_id.clone(),
                        alert_id: String::new(),
                        project_id: schedule.project_id.clone(),
                        project_sequence,
                    },
                )
                .into())
            }
            AlertRowData::Escalation(schedule) => {
                let due = Timestamp::parse(&schedule.schedule)
                    .ok_or_else(|| BoxError::from(format!("invalid escalation schedule '{}'", schedule.schedule)))?;
                let project_sequence =
                    if schedule.project_id.is_empty() { String::new() } else { schedule.project_internal_id.clone() };
                Ok(Entry::new(
                    At::new(due.into()).catch_up(),
                    AlertPayload {
                        monitor_id: String::new(),
                        alert_id: schedule.resource_id.clone(),
                        project_id: schedule.project_id.clone(),
                        project_sequence,
                    },
                )
                .into())
            }
        }
    }
}

/// Standard IEEE 802.3 CRC-32 matching 64-bit PHP's `crc32($string)` (`0xEDB88320`).
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_schedule::{Entry, Made, Row, Source};

    use super::{
        AlertPayload, AlertsSource, FixedIntervalResolver, INTERVAL_PAGE_SIZE, IntervalResolver,
        RESOURCE_TYPE_ESCALATION, RESOURCE_TYPE_MONITOR, crc32_ieee,
    };
    use crate::db::{ScheduleRow, ScheduleStore};

    struct FakeStore {
        active_monitors: Vec<ScheduleRow>,
        active_escalations: Vec<ScheduleRow>,
        since_monitors: Vec<ScheduleRow>,
        since_escalations: Vec<ScheduleRow>,
    }

    impl ScheduleStore for FakeStore {
        async fn list_active(&self, _region: &str, resource_type: &str) -> Result<Vec<ScheduleRow>, String> {
            match resource_type {
                RESOURCE_TYPE_MONITOR => Ok(self.active_monitors.clone()),
                RESOURCE_TYPE_ESCALATION => Ok(self.active_escalations.clone()),
                _ => Ok(Vec::new()),
            }
        }

        async fn list_since(
            &self,
            _region: &str,
            resource_type: &str,
            _since: OffsetDateTime,
        ) -> Result<Vec<ScheduleRow>, String> {
            match resource_type {
                RESOURCE_TYPE_MONITOR => Ok(self.since_monitors.clone()),
                RESOURCE_TYPE_ESCALATION => Ok(self.since_escalations.clone()),
                _ => Ok(Vec::new()),
            }
        }

        async fn retry_escalation(&self, _region: &str, _alert_id: &str, _now: OffsetDateTime) -> Result<(), String> {
            Ok(())
        }
    }

    struct MapResolver {
        map: HashMap<String, u64>,
        page_sizes: Arc<Mutex<Vec<usize>>>,
    }

    impl IntervalResolver for MapResolver {
        async fn resolve(&self, page: &[ScheduleRow]) -> Result<HashMap<String, u64>, String> {
            self.page_sizes.lock().unwrap().push(page.len());
            let mut out = HashMap::new();
            for row in page {
                if let Some(&val) = self.map.get(&row.id) {
                    out.insert(row.id.clone(), val);
                }
            }
            Ok(out)
        }
    }

    fn monitor_row(seq: &str, id: &str, resource_id: &str, project_id: &str, project_seq: &str) -> ScheduleRow {
        ScheduleRow {
            sequence: seq.to_owned(),
            id: id.to_owned(),
            resource_type: RESOURCE_TYPE_MONITOR.to_owned(),
            resource_id: resource_id.to_owned(),
            resource_internal_id: format!("m-{seq}"),
            project_id: project_id.to_owned(),
            project_internal_id: project_seq.to_owned(),
            schedule: String::new(),
            active: true,
            resource_updated_at: "2026-12-17T10:00:00.000+00:00".to_owned(),
        }
    }

    fn escalation_row(seq: &str, id: &str, alert_id: &str, at: &str, active: bool) -> ScheduleRow {
        ScheduleRow {
            sequence: seq.to_owned(),
            id: id.to_owned(),
            resource_type: RESOURCE_TYPE_ESCALATION.to_owned(),
            resource_id: alert_id.to_owned(),
            resource_internal_id: format!("a-{seq}"),
            project_id: "proj-1".to_owned(),
            project_internal_id: "42".to_owned(),
            schedule: at.to_owned(),
            active,
            resource_updated_at: "2026-12-17T10:05:00.000+00:00".to_owned(),
        }
    }

    fn entry<S: Source<Loaded = ()>>(source: &S, row: &Row<S::Data>) -> Entry<S::Payload> {
        match source.make(row, &()).unwrap() {
            Made::Entry(entry) => entry,
            Made::Gone => panic!("row {} is gone", row.id),
        }
    }

    #[test]
    fn crc32_matches_standard_php_vectors() {
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b"monitor-abc"), 0x7184_C1A3);
    }

    #[tokio::test]
    async fn snapshot_combines_monitors_and_escalations_with_version_and_triggers() {
        let store = Arc::new(FakeStore {
            active_monitors: vec![
                monitor_row("10", "sched-a", "123456789", "proj-1", "42"),
                monitor_row("11", "sched-org", "org-monitor-1", "", "99"),
                monitor_row("12", "sched-dropped", "mon-drop", "proj-1", "42"),
            ],
            active_escalations: vec![
                escalation_row("20", "esc-1", "alert-1", "2026-12-17 10:15:00.000", true),
                escalation_row("21", "esc-empty", "alert-2", "", true),
            ],
            since_monitors: Vec::new(),
            since_escalations: Vec::new(),
        });

        let page_sizes = Arc::new(Mutex::new(Vec::new()));
        let resolver = MapResolver {
            map: HashMap::from([("sched-a".to_owned(), 60), ("sched-org".to_owned(), 3600)]),
            page_sizes: Arc::clone(&page_sizes),
        };
        let source = AlertsSource::new(store, resolver, "fra");
        let rows = source.snapshot().await.unwrap();

        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].id, "10");
        assert_eq!(rows[0].version, "2026-12-17T10:00:00.000+00:00:60");
        assert!(rows[0].active);
        assert_eq!(rows[0].active_from, Some(datetime!(2026-12-17 10:00:00 UTC)));

        // Omitted from resolver map => inactive with empty interval suffix.
        assert_eq!(rows[2].id, "12");
        assert_eq!(rows[2].version, "2026-12-17T10:00:00.000+00:00:");
        assert!(!rows[2].active);

        // Monitor trigger offset matches crc32("123456789") % 60 = 0xCBF43926 % 60 = 2s.
        let mon_entry = entry(&source, &rows[0]);
        let expected_offset = u64::from(0xCBF4_3926u32) % 60;
        let due = mon_entry
            .trigger
            .occurrences_between(datetime!(2026-12-17 10:00:00 UTC), datetime!(2026-12-17 10:01:00 UTC));
        assert_eq!(due, vec![datetime!(2026-12-17 10:00:00 UTC) + std::time::Duration::from_secs(expected_offset)]);
        assert_eq!(
            mon_entry.payload,
            AlertPayload {
                monitor_id: "123456789".to_owned(),
                alert_id: String::new(),
                project_id: "proj-1".to_owned(),
                project_sequence: "42".to_owned(),
            }
        );

        // Monitor with empty projectId drops projectInternalId too.
        let org_entry = entry(&source, &rows[1]);
        assert_eq!(org_entry.payload.project_id, "");
        assert_eq!(org_entry.payload.project_sequence, "");

        // Escalation trigger uses At(..., catchUp: true) and marks empty schedule inactive.
        assert_eq!(rows[3].id, "20");
        assert_eq!(rows[3].version, "2026-12-17T10:05:00.000+00:00");
        assert!(rows[3].active);
        let esc_entry = entry(&source, &rows[3]);
        assert!(!esc_entry.trigger.recurring());
        // Catch-up: window after due still fires at window start.
        let catchup = esc_entry
            .trigger
            .occurrences_between(datetime!(2026-12-17 10:20:00 UTC), datetime!(2026-12-17 10:20:01 UTC));
        assert_eq!(catchup, vec![datetime!(2026-12-17 10:20:00 UTC)]);
        assert_eq!(esc_entry.payload.alert_id, "alert-1");
        assert_eq!(esc_entry.payload.monitor_id, "");

        assert_eq!(rows[4].id, "21");
        assert!(!rows[4].active);
    }

    #[tokio::test]
    async fn chunks_monitor_interval_resolution_by_page_size() {
        let monitors: Vec<ScheduleRow> = (0..(INTERVAL_PAGE_SIZE + 5))
            .map(|i| monitor_row(&i.to_string(), &format!("s-{i}"), &format!("m-{i}"), "p", "1"))
            .collect();
        let store = Arc::new(FakeStore {
            active_monitors: monitors,
            active_escalations: Vec::new(),
            since_monitors: Vec::new(),
            since_escalations: Vec::new(),
        });
        let page_sizes = Arc::new(Mutex::new(Vec::new()));
        let resolver = MapResolver { map: HashMap::new(), page_sizes: Arc::clone(&page_sizes) };
        let source = AlertsSource::new(store, resolver, "fra");
        let _ = source.snapshot().await.unwrap();
        assert_eq!(*page_sizes.lock().unwrap(), vec![INTERVAL_PAGE_SIZE, 5]);
    }

    #[tokio::test]
    async fn since_propagates_deactivations_and_fixed_resolver_applies_default() {
        let mut inactive = monitor_row("1", "s-1", "m-1", "p-1", "2");
        inactive.active = false;
        let store = Arc::new(FakeStore {
            active_monitors: Vec::new(),
            active_escalations: Vec::new(),
            since_monitors: vec![inactive],
            since_escalations: vec![escalation_row("2", "e-1", "a-1", "2026-12-17 10:15:00.000", false)],
        });
        let source = AlertsSource::new(store, FixedIntervalResolver::new(60), "fra");
        let rows = source.since(datetime!(2026-12-17 09:00:00 UTC)).await.unwrap().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(!rows[0].active);
        assert!(!rows[1].active);
    }

    #[tokio::test]
    async fn scheduler_rearms_escalation_on_retry_and_rephases_monitor_on_interval_change() {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::Duration;

        use utopia_schedule::{MemoryStore, Options, Scheduler, TestClock};

        struct MutableStore {
            monitors: Mutex<Vec<ScheduleRow>>,
            escalations: Mutex<Vec<ScheduleRow>>,
        }

        impl ScheduleStore for MutableStore {
            async fn list_active(&self, _region: &str, resource_type: &str) -> Result<Vec<ScheduleRow>, String> {
                match resource_type {
                    RESOURCE_TYPE_MONITOR => {
                        Ok(self.monitors.lock().unwrap().iter().filter(|r| r.active).cloned().collect())
                    }
                    RESOURCE_TYPE_ESCALATION => {
                        Ok(self.escalations.lock().unwrap().iter().filter(|r| r.active).cloned().collect())
                    }
                    _ => Ok(Vec::new()),
                }
            }

            async fn list_since(
                &self,
                _region: &str,
                resource_type: &str,
                _since: OffsetDateTime,
            ) -> Result<Vec<ScheduleRow>, String> {
                match resource_type {
                    RESOURCE_TYPE_MONITOR => Ok(self.monitors.lock().unwrap().clone()),
                    RESOURCE_TYPE_ESCALATION => Ok(self.escalations.lock().unwrap().clone()),
                    _ => Ok(Vec::new()),
                }
            }

            async fn retry_escalation(
                &self,
                _region: &str,
                _alert_id: &str,
                _now: OffsetDateTime,
            ) -> Result<(), String> {
                Ok(())
            }
        }

        struct DynamicResolver(Arc<AtomicU64>);
        impl IntervalResolver for DynamicResolver {
            async fn resolve(&self, page: &[ScheduleRow]) -> Result<HashMap<String, u64>, String> {
                let v = self.0.load(Ordering::Relaxed);
                Ok(page.iter().map(|r| (r.id.clone(), v)).collect())
            }
        }

        let mut mon = monitor_row("1", "s-1", "123456789", "proj-1", "42");
        mon.resource_updated_at = "2026-12-17T09:59:30.000+00:00".to_owned();
        let mut esc = escalation_row("2", "e-1", "alert-1", "2026-12-17 10:00:05.000", true);
        esc.resource_updated_at = "2026-12-17T09:59:30.000+00:00".to_owned();
        let store = Arc::new(MutableStore { monitors: Mutex::new(vec![mon]), escalations: Mutex::new(vec![esc]) });
        let interval = Arc::new(AtomicU64::new(60));
        let source = AlertsSource::new(Arc::clone(&store), DynamicResolver(Arc::clone(&interval)), "fra");

        let clock = Arc::new(TestClock::new(datetime!(2026-12-17 10:00:00 UTC)));
        let mut scheduler = Scheduler::new(source, MemoryStore::new(), Arc::clone(&clock), Options::default()).unwrap();

        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 2);
        // Prime watermark at 10:00:00.
        assert!(scheduler.tick().await.unwrap().is_empty());
        scheduler.commit().await.unwrap();

        // Advance to 10:00:10 -> monitor (offset crc32 % 60 = 2s) and escalation (at 10:00:05) both fire.
        clock.advance(Duration::from_secs(10));
        let due = scheduler.tick().await.unwrap();
        assert_eq!(due.len(), 2);
        assert_eq!(due[0].payload.monitor_id, "123456789");
        assert_eq!(due[1].payload.alert_id, "alert-1");
        scheduler.commit().await.unwrap();

        // Reconciling without version change keeps the delivered one-shot tombstoned.
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 1);

        // Retry updates schedule & resourceUpdatedAt -> escalation is re-armed.
        {
            let mut esc = store.escalations.lock().unwrap();
            esc[0].schedule = "2026-12-17 10:00:20.000".to_owned();
            esc[0].resource_updated_at = "2026-12-17T10:00:10.000+00:00".to_owned();
        }
        // Change monitor interval from 60s to 10s -> full snapshot re-registers monitor on 10s cadence.
        interval.store(10, Ordering::Relaxed);
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 2);

        clock.advance(Duration::from_secs(12));
        let due = scheduler.tick().await.unwrap();
        assert!(due.iter().any(|o| o.payload.alert_id == "alert-1"));
        assert!(due.iter().any(|o| o.payload.monitor_id == "123456789"));
        scheduler.commit().await.unwrap();
    }
}
