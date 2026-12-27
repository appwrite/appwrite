//! The active cohort: each project accessed in the last 30 days is published to the deletes queue
//! once per period, at a second of the period its ID hashes to.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use time::OffsetDateTime;
use time::macros::format_description;
use utopia_cache::Cache;
use utopia_database::adapter::pool::{Pool, PoolOptions};
use utopia_database::value::to_text;
use utopia_database::{Authorization, Database, Document, PermissionType, Query};
use utopia_schedule::{BoxError, Clock, Entry, Interval, Made, Occurrence, Options, Row, Source, SystemClock};

pub const COHORT: &str = "active";

/// How long after its last access a project is still active.
const INACTIVITY: time::Duration = time::Duration::days(30);
/// Projects read per query.
const PAGE: usize = 1000;
/// Seconds the oldest message of the deletes queue may have waited before projects are skipped.
const LAG: u64 = 60;

/// How often the projects are read, and how long a missed one is still published: each at most once
/// per period of `period` seconds.
pub fn options(period: i64) -> Options {
    let at_most = |seconds: u64| Some(Duration::from_secs(period.unsigned_abs().min(seconds)));
    Options {
        sync: at_most(60).unwrap_or_default(),
        snapshot: at_most(3600),
        recover: at_most(300),
        ..Options::default()
    }
}

/// The platform database at `dsn`, its tables prefixed with `namespace`. It connects on first use,
/// so a database that is down does not keep the inactive cohort from starting.
pub fn connect(dsn: &str, namespace: &str) -> utopia_database::Result<Database> {
    let pool = Pool::from_dsn(dsn, PoolOptions::new("console").size(2))?;
    let database = Database::new(Arc::new(pool), Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None))));
    if database.database().is_empty() {
        database.set_database("appwrite");
    }
    database.set_namespace(namespace);
    configure(&database);
    Ok(database)
}

/// Projects are read whoever owns them, and without the filters that load what belongs to them.
fn configure(database: &Database) {
    database.set_authorization(Arc::new(Authorization::new(false)));
    database.set_filtering(false);
}

/// The active projects of a region.
pub struct Projects<C = SystemClock> {
    database: Database,
    period: i64,
    region: String,
    clock: C,
}

impl Projects {
    pub fn new(database: Database, period: i64, region: impl Into<String>) -> Self {
        Self { database, period, region: region.into(), clock: SystemClock }
    }
}

impl<C: Clock> Projects<C> {
    /// Every project accessed at `moment` or later, by sequence: `accessedAt` can change meanwhile.
    async fn accessed_since(&self, moment: OffsetDateTime, attributes: &[&str]) -> Result<Vec<Document>, BoxError> {
        let moment = moment
            .to_offset(time::UtcOffset::UTC)
            .format(format_description!("[year]-[month]-[day] [hour]:[minute]:[second].[subsecond digits:3]"))?;
        let mut projects: Vec<Document> = Vec::new();
        loop {
            let mut queries = vec![
                Query::equal("region", [self.region.as_str()]),
                Query::greater_than_equal("accessedAt", moment.as_str()),
                Query::order_asc("$sequence", None),
                Query::select(attributes.iter().copied()),
                Query::limit(PAGE as i64),
            ];
            queries.extend(projects.last().map(Query::cursor_after));
            let page = self.database.find("projects", queries, PermissionType::Read).await?;
            let last = page.len() < PAGE;
            projects.extend(page);
            if last {
                return Ok(projects);
            }
        }
    }
}

fn row(project: &Document) -> Row<()> {
    Row::new(project.id(), project.sequence().map(to_text).unwrap_or_default(), ())
}

impl<C: Clock> Source for Projects<C> {
    type Data = ();
    type Loaded = ();
    type Payload = ();

    async fn snapshot(&self) -> Result<Vec<Row<()>>, BoxError> {
        let projects = self.accessed_since(self.clock.now() - INACTIVITY, &["$id", "$sequence"]).await?;
        Ok(projects.iter().map(row).collect())
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<()>>>, BoxError> {
        let projects = self.accessed_since(moment, &["$id", "$sequence", "accessedAt"]).await?;
        let rows = projects.iter().map(|project| {
            // A project first seen here is owed what fell due since it was accessed.
            match project.get("accessedAt").map(to_text).as_deref().and_then(moment_of) {
                Some(accessed) => row(project).active_from(accessed),
                None => row(project),
            }
        });
        Ok(Some(rows.collect()))
    }

    async fn load(&self, _: &[&Row<()>]) -> Result<(), BoxError> {
        Ok(())
    }

    fn make(&self, row: &Row<()>, _: &()) -> Result<Made<()>, BoxError> {
        let offset = i64::from(crc32(row.id.as_bytes())) % self.period;
        let every = Interval::new(Duration::from_secs(self.period.unsigned_abs()))?;
        Ok(Entry::new(every.anchored_at(OffsetDateTime::from_unix_timestamp(offset)?), ()).into())
    }
}

/// The moment a database wrote, in UTC unless it names an offset.
fn moment_of(text: &str) -> Option<OffsetDateTime> {
    let moment = php_std::datetime::DateTime::new(text.as_bytes(), None, &php_std::datetime::TzInfo::utc()).ok()?;
    OffsetDateTime::from_unix_timestamp(moment.timestamp()).ok()
}

/// PHP's `crc32()`.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg()))
    })
}

/// Why projects were not published, or were without knowing whether the queue keeps up.
#[derive(Debug)]
pub enum Refused {
    /// The deletes queue's oldest message has waited `age` seconds, so `skipped` projects wait for
    /// their next turn.
    Behind { age: u64, skipped: usize },
    /// The queue's age could not be read. The projects were published.
    Unread(BoxError),
}

/// Hands each due project to the deletes queue.
#[derive(Default)]
pub struct Dispatcher {
    /// The latest due second published, and the projects published within it: a tick delivered again
    /// after a refused publish sends only what is left of it.
    watermark: i64,
    published: HashSet<String>,
}

impl Dispatcher {
    /// Publishes every project not published yet, unless the queue is behind. A project `publish`
    /// refuses fails the hand-over, so the tick is not committed and is delivered again.
    pub async fn dispatch(
        &mut self,
        occurrences: Vec<Occurrence<()>>,
        age: impl AsyncFn() -> Result<u64, BoxError>,
        publish: impl AsyncFn(Value) -> Result<(), BoxError>,
    ) -> Result<Option<Refused>, BoxError> {
        let pending: Vec<_> = occurrences
            .into_iter()
            .filter(|occurrence| {
                let due = occurrence.due.unix_timestamp();
                due > self.watermark || (due == self.watermark && !self.published.contains(&occurrence.id))
            })
            .collect();
        if pending.is_empty() {
            return Ok(None);
        }
        let unread = match age().await {
            Ok(age) if age >= LAG => return Ok(Some(Refused::Behind { age, skipped: pending.len() })),
            Ok(_) => None,
            Err(error) => Some(Refused::Unread(error)),
        };
        for occurrence in pending {
            let due = occurrence.due.unix_timestamp();
            if due > self.watermark {
                self.watermark = due;
                self.published.clear();
            }
            publish(message(&occurrence)).await?;
            self.published.insert(occurrence.id);
        }
        Ok(unread)
    }
}

/// `Appwrite\Event\Message\Delete`, with what the deletes worker finds the project by: its ID, and
/// the sequence that tells it from a later project of the same ID.
fn message(occurrence: &Occurrence<()>) -> Value {
    json!({
        "project": { "$id": occurrence.id, "$sequence": occurrence.version },
        "type": "maintenance",
        "document": null,
        "resource": null,
        "resourceType": null,
        "datetime": null,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::time::Duration;

    use serde_json::{Value, json};
    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_cache::Cache;
    use utopia_database::adapter::memory::Memory;
    use utopia_database::attribute::Attribute;
    use utopia_database::collection::Collection;
    use utopia_database::value::Array;
    use utopia_database::{Database, Document, Value as DatabaseValue};
    use utopia_schedule::{Made, MemoryStore, Row, Scheduler, Source, TestClock};

    use super::{Dispatcher, INACTIVITY, Projects, Refused, configure, crc32, options};

    const NOW: OffsetDateTime = datetime!(2026-03-02 06:00:00 UTC);
    const SECOND: time::Duration = time::Duration::SECOND;

    type Project<'a> = (&'a str, i64, Option<OffsetDateTime>, &'a str);

    /// A platform database holding projects by ID, sequence, last access and region.
    async fn database(projects: &[Project<'_>]) -> Database {
        let database = Database::new(Arc::new(Memory::new()), Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None))));
        database.set_database("appwrite").set_namespace("_console");
        configure(&database);
        database.create(None).await.unwrap();
        let attributes = vec![
            Attribute::string("region", 64),
            Attribute::datetime("accessedAt"),
            // Decoding it would need a filter only the API has.
            Attribute::string("platforms", 64).filters(["subQueryPlatforms"]),
        ];
        let collection =
            Collection::create("projects", "projects", attributes, Vec::new(), None, false, Array::new()).unwrap();
        database.create_collection(collection).await.unwrap();
        for project in projects {
            insert(&database, project).await;
        }
        database
    }

    async fn insert(database: &Database, &(id, sequence, accessed, region): &Project<'_>) {
        let mut project = Document::empty();
        project.put("$id", DatabaseValue::from(id));
        project.put("$sequence", DatabaseValue::from(sequence.to_string().as_str()));
        project.put("region", DatabaseValue::from(region));
        let accessed = accessed.map(|at| at.format(&time::format_description::well_known::Rfc3339).unwrap());
        project.put("accessedAt", accessed.map_or(DatabaseValue::Null, |at| DatabaseValue::from(at.as_str())));
        database.create_document("projects", project).await.unwrap();
    }

    fn source(database: Database, period: i64, clock: &Arc<TestClock>) -> Projects<Arc<TestClock>> {
        Projects { database, period, region: "fra".to_owned(), clock: clock.clone() }
    }

    fn listed(rows: &[Row<()>]) -> Vec<(&str, &str, Option<OffsetDateTime>)> {
        rows.iter().map(|row| (row.id.as_str(), row.version.as_str(), row.active_from)).collect()
    }

    #[tokio::test]
    async fn a_snapshot_lists_the_regions_projects_accessed_within_thirty_days() {
        let edge = NOW - INACTIVITY;
        let database = database(&[
            ("fresh", 10, Some(NOW - SECOND), "fra"),
            ("edge", 20, Some(edge), "fra"),
            ("old", 30, Some(edge - SECOND), "fra"),
            ("never", 40, None, "fra"),
            ("elsewhere", 50, Some(NOW), "syd"),
        ])
        .await;

        let rows = source(database, 3600, &Arc::new(TestClock::new(NOW))).snapshot().await.unwrap();
        assert_eq!(listed(&rows), [("fresh", "10", None), ("edge", "20", None)]);
    }

    #[tokio::test]
    async fn a_sync_lists_projects_accessed_since_with_when() {
        let (exact, newer) = (NOW - 60 * SECOND, NOW - 10 * SECOND);
        let database = database(&[
            ("earlier", 1, Some(exact - SECOND), "fra"),
            ("exact", 2, Some(exact), "fra"),
            ("newer", 3, Some(newer), "fra"),
            ("elsewhere", 4, Some(newer), "syd"),
        ])
        .await;

        let rows = source(database, 3600, &Arc::new(TestClock::new(NOW))).since(exact).await.unwrap().unwrap();
        assert_eq!(listed(&rows), [("exact", "2", Some(exact)), ("newer", "3", Some(newer))]);
    }

    #[tokio::test]
    async fn projects_past_the_first_page_are_listed() {
        let ids: Vec<String> = (1..=1050).map(|n| format!("project-{n}")).collect();
        let projects: Vec<Project> =
            ids.iter().zip(1..).map(|(id, sequence)| (id.as_str(), sequence, Some(NOW), "fra")).collect();

        let rows = source(database(&projects).await, 3600, &Arc::new(TestClock::new(NOW))).snapshot().await.unwrap();
        assert_eq!(rows.iter().map(|row| &row.id).collect::<Vec<_>>(), ids.iter().collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn a_project_is_due_once_a_period_at_the_second_its_id_hashes_to() {
        // php -r 'echo crc32("console") % 3600;'
        assert_eq!(crc32(b"console") % 3600, 2246);

        let source = source(database(&[]).await, 3600, &Arc::new(TestClock::new(NOW)));
        let Made::Entry(entry) = source.make(&Row::new("console", "1", ()), &()).unwrap() else { panic!("no entry") };
        let day = entry.trigger.occurrences_between(NOW, NOW + 7200 * SECOND);
        assert_eq!(day, [NOW + 2246 * SECOND, NOW + 5846 * SECOND]);
    }

    /// Runs `scheduler` for `seconds`, and returns what it published: when, and to whom.
    async fn publish(
        scheduler: &mut Scheduler<Projects<Arc<TestClock>>, MemoryStore, Arc<TestClock>>,
        clock: &TestClock,
        seconds: i64,
    ) -> Vec<(i64, String)> {
        let published = RefCell::new(Vec::new());
        let mut dispatcher = Dispatcher::default();
        let (start, end) = (clock_now(clock), clock_now(clock) + seconds);
        let stop = std::future::poll_fn(|cx| {
            cx.waker().wake_by_ref();
            if clock_now(clock) >= end { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
        });
        let publish = async |message: Value| {
            let id = message["project"]["$id"].as_str().unwrap().to_owned();
            published.borrow_mut().push((clock_now(clock) - start, id));
            Ok(())
        };
        let handler = async |due| {
            dispatcher.dispatch(due, async || Ok(0), &publish).await?;
            Ok(())
        };
        scheduler.run(handler, stop).await.unwrap();
        published.into_inner()
    }

    fn clock_now(clock: &TestClock) -> i64 {
        utopia_schedule::Clock::now(clock).unix_timestamp()
    }

    #[tokio::test]
    async fn projects_are_published_across_the_period_until_they_go_inactive() {
        let clock = Arc::new(TestClock::new(NOW));
        let ids: Vec<String> = (1..=40).map(|n| format!("active-{n}")).collect();
        let mut projects: Vec<Project> =
            ids.iter().zip(1..).map(|(id, sequence)| (id.as_str(), sequence, Some(NOW), "fra")).collect();
        // Active for the first period only.
        projects.push(("leaving", 41, Some(NOW - INACTIVITY + 30 * SECOND), "fra"));
        let source = source(database(&projects).await, 60, &clock);
        let mut scheduler = Scheduler::new(source, MemoryStore::new(), clock.clone(), options(60)).unwrap();

        let first = publish(&mut scheduler, &clock, 61).await;
        let mut reached: Vec<&str> = first.iter().map(|(_, id)| id.as_str()).collect();
        reached.sort_unstable();
        reached.dedup();
        assert_eq!((first.len(), reached.len()), (41, 41));
        let mut seconds: Vec<i64> = first.iter().map(|(second, _)| *second).collect();
        seconds.dedup();
        assert!(seconds.len() > 15, "{seconds:?}");

        let second = publish(&mut scheduler, &clock, 60).await;
        assert_eq!(second.len(), 40);
        assert!(second.iter().all(|(_, id)| id != "leaving"));
    }

    #[tokio::test]
    async fn a_project_is_owed_what_fell_due_between_its_access_and_the_next_sync() {
        let clock = Arc::new(TestClock::new(NOW));
        let id =
            (0..).map(|n| format!("late-{n}")).find(|id| (20..50).contains(&(crc32(id.as_bytes()) % 3600))).unwrap();
        let source = source(database(&[]).await, 3600, &clock);
        let database = source.database.clone();
        let mut scheduler = Scheduler::new(source, MemoryStore::new(), clock.clone(), options(3600)).unwrap();
        assert_eq!(publish(&mut scheduler, &clock, 10).await, []);

        insert(&database, &(&id, 99, Some(NOW + 10 * SECOND), "fra")).await;
        let published = publish(&mut scheduler, &clock, 60).await;
        assert_eq!(published.iter().map(|(_, id)| id).collect::<Vec<_>>(), [&id]);
    }

    fn due(id: &str, second: i64) -> utopia_schedule::Occurrence<()> {
        let due = NOW + time::Duration::seconds(second);
        utopia_schedule::Occurrence { id: id.to_owned(), version: "7".to_owned(), due, payload: () }
    }

    #[tokio::test]
    async fn a_message_is_what_the_deletes_worker_reads() {
        let sent = RefCell::new(Vec::new());
        let publish = async |message| {
            sent.borrow_mut().push(message);
            Ok(())
        };
        Dispatcher::default().dispatch(vec![due("p", 0)], async || Ok(59), publish).await.unwrap();
        let expected = json!({
            "project": { "$id": "p", "$sequence": "7" },
            "type": "maintenance",
            "document": null,
            "resource": null,
            "resourceType": null,
            "datetime": null,
        });
        assert_eq!(*sent.borrow(), [expected]);
    }

    #[tokio::test]
    async fn a_redelivered_tick_sends_only_what_was_not_published() {
        let sent = RefCell::new(Vec::new());
        let refuse = RefCell::new(Some("c"));
        let publish = async |message: Value| {
            let id = message["project"]["$id"].as_str().unwrap().to_owned();
            if refuse.borrow_mut().take_if(|refused| *refused == id).is_some() {
                return Err("queue unavailable".into());
            }
            sent.borrow_mut().push(id);
            Ok(())
        };
        let mut dispatcher = Dispatcher::default();
        let tick = || vec![due("a", 0), due("b", 1), due("c", 1), due("d", 2)];

        let refused = dispatcher.dispatch(tick(), async || Ok(0), &publish).await.unwrap_err();
        assert_eq!(refused.to_string(), "queue unavailable");
        dispatcher.dispatch(tick(), async || Ok(0), &publish).await.unwrap();
        assert_eq!(*sent.borrow(), ["a", "b", "c", "d"]);
    }

    #[tokio::test]
    async fn projects_are_skipped_while_the_deletes_queue_is_behind() {
        let sent = RefCell::new(0);
        let publish = async |_| {
            *sent.borrow_mut() += 1;
            Ok(())
        };
        let mut dispatcher = Dispatcher::default();

        let skipped = dispatcher.dispatch(vec![due("a", 0), due("b", 0)], async || Ok(60), &publish).await.unwrap();
        assert!(matches!(skipped, Some(Refused::Behind { age: 60, skipped: 2 })), "{skipped:?}");
        assert_eq!(*sent.borrow(), 0);

        // An age that cannot be read holds nothing back: a queue that is down refuses the publish.
        let unread = dispatcher.dispatch(vec![due("a", 1)], async || Err("timed out".into()), &publish).await.unwrap();
        assert!(matches!(unread, Some(Refused::Unread(_))), "{unread:?}");
        assert_eq!(*sent.borrow(), 1);
    }

    #[test]
    fn a_short_period_reads_the_projects_at_least_once_within_it() {
        assert_eq!(options(30).sync, Duration::from_secs(30));
        assert_eq!(options(30).recover, Some(Duration::from_secs(30)));
        assert_eq!(options(86_400).sync, Duration::from_secs(60));
        assert_eq!(options(86_400).snapshot, Some(Duration::from_secs(3600)));
        assert_eq!(options(86_400).recover, Some(Duration::from_secs(300)));
    }
}
