//! Schedule source for `task-stats-resources`, mirroring `Appwrite\Schedule\Source\Stats`.
//!
//! Emits:
//! - `"concurrency"` on an unshifted `Interval(interval)`.
//! - Every project accessed within the last 24h in the configured region, on
//!   `Shifted::later(Interval(interval), crc32_ieee(id) % interval)` so sweeps spread evenly
//!   across the interval while keeping each project's slot stable across deploys.
//! - Any configured static `extra_projects` IDs in `snapshot()`.

use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use utopia_schedule::{BoxError, Clock, Entry, Interval, Made, Row, Shifted, Source, SystemClock};

use crate::projects::ProjectLister;

/// Special schedule entry ID for realtime concurrency sampling (`Stats::CONCURRENCY`).
pub const CONCURRENCY_ID: &str = "concurrency";
/// Lookback window for full snapshot project listing (`P1D`).
const SNAPSHOT_LOOKBACK: time::Duration = time::Duration::hours(24);

/// Payload carried by each scheduled occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleItem {
    Concurrency,
    Project(String),
}

/// [`utopia_schedule::Source`] feeding [`utopia_schedule::Scheduler`].
pub struct StatsSource<L, C = SystemClock> {
    lister: Arc<L>,
    clock: C,
    region: String,
    interval: u64,
    extra_projects: Vec<String>,
}

impl<L: ProjectLister> StatsSource<L, SystemClock> {
    pub fn new(lister: Arc<L>, region: impl Into<String>, interval: u64, extra_projects: Vec<String>) -> Self {
        Self::with_clock(lister, SystemClock, region, interval, extra_projects)
    }
}

impl<L: ProjectLister, C: Clock> StatsSource<L, C> {
    pub fn with_clock(
        lister: Arc<L>,
        clock: C,
        region: impl Into<String>,
        interval: u64,
        extra_projects: Vec<String>,
    ) -> Self {
        Self { lister, clock, region: region.into(), interval: interval.max(1), extra_projects }
    }
}

impl<L: ProjectLister + 'static, C: Clock + Send + Sync + 'static> Source for StatsSource<L, C> {
    type Data = ();
    type Loaded = ();
    type Payload = ScheduleItem;

    async fn snapshot(&self) -> Result<Vec<Row<()>>, BoxError> {
        let since = self.clock.now() - SNAPSHOT_LOOKBACK;
        let project_ids = self.lister.list_active(&self.region, since).await?;

        let mut rows = Vec::with_capacity(project_ids.len() + 1 + self.extra_projects.len());
        rows.push(Row::new(CONCURRENCY_ID, "", ()));
        for id in project_ids {
            rows.push(Row::new(id, "", ()));
        }
        for id in &self.extra_projects {
            rows.push(Row::new(id.as_str(), "", ()));
        }
        Ok(rows)
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<()>>>, BoxError> {
        let project_ids = self.lister.list_active(&self.region, moment).await?;
        let rows = project_ids.into_iter().map(|id| Row::new(id, "", ())).collect();
        Ok(Some(rows))
    }

    async fn load(&self, _: &[&Row<()>]) -> Result<(), BoxError> {
        Ok(())
    }

    fn make(&self, row: &Row<()>, _: &()) -> Result<Made<ScheduleItem>, BoxError> {
        let period = Duration::from_secs(self.interval);
        if row.id == CONCURRENCY_ID {
            return Ok(Entry::new(Interval::new(period)?, ScheduleItem::Concurrency).into());
        }

        let offset = Duration::from_secs(project_slot(&row.id, self.interval));
        let trigger = Shifted::later(Interval::new(period)?, offset);
        Ok(Entry::new(trigger, ScheduleItem::Project(row.id.clone())).into())
    }
}

/// Slot offset in `[0, interval)` matching PHP's `\abs(\crc32($id)) % $interval` on 64-bit PHP
/// (where `crc32()` returns the unsigned IEEE 802.3 CRC-32 value as a non-negative `int`).
pub fn project_slot(id: &str, interval: u64) -> u64 {
    u64::from(crc32_ieee(id.as_bytes())) % interval
}

/// Standard IEEE 802.3 CRC-32 (polynomial `0xEDB88320`), bit-identical to PHP's `crc32()`.
fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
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
    use std::sync::{Arc, Mutex};

    use time::OffsetDateTime;
    use utopia_schedule::{Entry, Made, Row, Source, TestClock};

    use super::{CONCURRENCY_ID, ScheduleItem, StatsSource, crc32_ieee, project_slot};
    use crate::projects::ProjectLister;

    struct FakeLister {
        ids: Vec<String>,
        calls: Mutex<Vec<(String, OffsetDateTime)>>,
    }

    impl ProjectLister for FakeLister {
        async fn list_active(&self, region: &str, accessed_since: OffsetDateTime) -> Result<Vec<String>, String> {
            self.calls.lock().unwrap().push((region.to_owned(), accessed_since));
            Ok(self.ids.clone())
        }
    }

    fn entry<S: Source<Loaded = ()>>(source: &S, row: &Row<S::Data>) -> Entry<S::Payload> {
        match source.make(row, &()).unwrap() {
            Made::Entry(entry) => entry,
            Made::Gone => panic!("row {} is gone", row.id),
        }
    }

    #[test]
    fn crc32_matches_php_crc32_and_project_slot() {
        // Verified against `php -r 'echo crc32("123456789"), "\n", crc32("console"), "\n";'`
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b"console"), 906_219_446);
        assert_eq!(project_slot("console", 3600), 2246);
        assert_eq!(project_slot("123456789", 3600), u64::from(0xCBF4_3926_u32) % 3600);
    }

    #[tokio::test]
    async fn snapshot_lists_concurrency_active_projects_and_optional_extra_projects() {
        let now = OffsetDateTime::from_unix_timestamp(1_765_480_800).unwrap();
        let lister = Arc::new(FakeLister { ids: vec!["p1".into(), "p2".into()], calls: Mutex::default() });

        let with_extra =
            StatsSource::with_clock(lister.clone(), TestClock::new(now), "default", 3600, vec!["extra-1".into()]);
        let rows = with_extra.snapshot().await.unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, [CONCURRENCY_ID, "p1", "p2", "extra-1"]);

        let concurrency = entry(&with_extra, &rows[0]);
        assert_eq!(concurrency.payload, ScheduleItem::Concurrency);
        let extra_entry = entry(&with_extra, &rows[3]);
        assert_eq!(extra_entry.payload, ScheduleItem::Project("extra-1".to_owned()));

        let plain = StatsSource::with_clock(lister.clone(), TestClock::new(now), "default", 3600, Vec::new());
        let rows = plain.snapshot().await.unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, [CONCURRENCY_ID, "p1", "p2"]);

        let since = plain.since(now).await.unwrap().unwrap();
        let since_ids: Vec<&str> = since.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(since_ids, ["p1", "p2"]);
    }
}
