//! Schedule source for `task-stats-resources`, combining CE's `Appwrite\Schedule\Source\Stats`
//! with Cloud's manager-region `console` scheduling (`Appwrite\Cloud\Schedule\Source\Stats`).
//!
//! Emits:
//! - `"concurrency"` on an unshifted `Interval(interval)`.
//! - Every project accessed within the last 24h in the configured region, on
//!   `Shifted::later(Interval(interval), crc32_ieee(id) % interval)` so sweeps spread evenly
//!   across the interval while keeping each project's slot stable across deploys.
//! - `"console"` when `include_console` is enabled (Appwrite Cloud manager region `fra`).

use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use utopia_schedule::{BoxError, Clock, Entry, Interval, Row, Shifted, Source, SystemClock};

use crate::projects::ProjectLister;

/// Special schedule entry ID for realtime concurrency sampling (`Stats::CONCURRENCY`).
pub const CONCURRENCY_ID: &str = "concurrency";
/// Special project ID scheduled on the Cloud manager region (`Cloud\Schedule\Source\Stats::CONSOLE`).
pub const CONSOLE_ID: &str = "console";
/// Cloud manager region that owns organization-level console resource counts (`REGION_MANAGER`).
pub const REGION_MANAGER: &str = "fra";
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
    include_console: bool,
}

impl<L: ProjectLister> StatsSource<L, SystemClock> {
    pub fn new(lister: Arc<L>, region: impl Into<String>, interval: u64, include_console: bool) -> Self {
        Self::with_clock(lister, SystemClock, region, interval, include_console)
    }
}

impl<L: ProjectLister, C: Clock> StatsSource<L, C> {
    pub fn with_clock(
        lister: Arc<L>,
        clock: C,
        region: impl Into<String>,
        interval: u64,
        include_console: bool,
    ) -> Self {
        Self { lister, clock, region: region.into(), interval: interval.max(1), include_console }
    }
}

impl<L: ProjectLister + 'static, C: Clock + Send + Sync + 'static> Source for StatsSource<L, C> {
    type Data = ();
    type Payload = ScheduleItem;

    async fn snapshot(&self) -> Result<Vec<Row<()>>, BoxError> {
        let since = self.clock.now() - SNAPSHOT_LOOKBACK;
        let project_ids = self.lister.list_active(&self.region, since).await?;

        let extra = if self.include_console { 2 } else { 1 };
        let mut rows = Vec::with_capacity(project_ids.len() + extra);
        rows.push(Row::new(CONCURRENCY_ID, "", ()));
        for id in project_ids {
            rows.push(Row::new(id, "", ()));
        }
        if self.include_console {
            rows.push(Row::new(CONSOLE_ID, "", ()));
        }
        Ok(rows)
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<()>>>, BoxError> {
        let project_ids = self.lister.list_active(&self.region, moment).await?;
        let rows = project_ids.into_iter().map(|id| Row::new(id, "", ())).collect();
        Ok(Some(rows))
    }

    async fn make(&self, row: &Row<()>) -> Result<Entry<ScheduleItem>, BoxError> {
        let period = Duration::from_secs(self.interval);
        if row.id == CONCURRENCY_ID {
            return Ok(Entry::new(Interval::new(period)?, ScheduleItem::Concurrency));
        }

        let offset = Duration::from_secs(project_slot(&row.id, self.interval));
        let trigger = Shifted::later(Interval::new(period)?, offset);
        Ok(Entry::new(trigger, ScheduleItem::Project(row.id.clone())))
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
    use utopia_schedule::{Source, TestClock};

    use super::{CONCURRENCY_ID, CONSOLE_ID, ScheduleItem, StatsSource, crc32_ieee, project_slot};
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

    #[test]
    fn crc32_matches_php_crc32_and_project_slot() {
        // Verified against `php -r 'echo crc32("123456789"), "\n", crc32("console"), "\n";'`
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b"console"), 906_219_446);
        assert_eq!(project_slot("console", 3600), 2246);
        assert_eq!(project_slot("123456789", 3600), u64::from(0xCBF4_3926_u32) % 3600);
    }

    #[tokio::test]
    async fn snapshot_includes_console_only_when_enabled() {
        let now = OffsetDateTime::from_unix_timestamp(1_765_480_800).unwrap();
        let lister = Arc::new(FakeLister { ids: vec!["p1".into(), "p2".into()], calls: Mutex::default() });

        let cloud_fra = StatsSource::with_clock(lister.clone(), TestClock::new(now), "fra", 3600, true);
        let rows = cloud_fra.snapshot().await.unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, [CONCURRENCY_ID, "p1", "p2", CONSOLE_ID]);

        let entry = cloud_fra.make(&rows[0]).await.unwrap();
        assert_eq!(entry.payload, ScheduleItem::Concurrency);
        let console_entry = cloud_fra.make(&rows[3]).await.unwrap();
        assert_eq!(console_entry.payload, ScheduleItem::Project(CONSOLE_ID.to_owned()));

        let ce = StatsSource::with_clock(lister.clone(), TestClock::new(now), "default", 3600, false);
        let rows = ce.snapshot().await.unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, [CONCURRENCY_ID, "p1", "p2"]);

        let since = ce.since(now).await.unwrap().unwrap();
        let since_ids: Vec<&str> = since.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(since_ids, ["p1", "p2"]);
    }
}
