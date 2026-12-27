//! One slot of the inactive cohort: which projects it owns, and when it publishes them.
//!
//! With integer sequences, block b of [`BLOCK`] sequences belongs to slot b % slots, which stays
//! stable as the table grows. Without them a project belongs to the slot its ID hashes to, and every
//! slot reads the whole cohort by page.
//!
//! Before each block or page it publishes, a sweep looks at the deletes queue. While its oldest
//! message has waited [`LAG`] seconds the sweep waits [`WAIT`] once, and if the queue is still behind
//! it sends the slot to the maintenance queue again with where to resume, so no job outlives a short
//! wait.
//!
//! An error ends the sweep. Repeating it is safe: maintaining a project twice does nothing the second
//! time.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::macros::format_description;
use utopia_database::datetime::format_tz;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_query::schema::ColumnType;
use utopia_schedule::{BoxError, Clock};

/// Sequences in a block.
const BLOCK: i64 = 100;
/// Projects read per query without integer sequences.
const PAGE: usize = 1000;
/// Seconds the oldest message of the deletes queue may have waited before a sweep holds back.
const LAG: u64 = 60;
/// How long a sweep waits for a queue that is behind.
const WAIT: Duration = Duration::from_secs(10);
/// How long after its last access a project is inactive.
const INACTIVITY: time::Duration = time::Duration::days(30);
/// What a message carries of a project. The deletes worker reads the rest.
const ATTRIBUTES: [&str; 7] = ["$id", "$sequence", "$createdAt", "teamId", "teamInternalId", "region", "database"];

/// A due moment of the cohort's cycle, as the maintenance scheduler publishes it and a sweep that
/// held back sends it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// The slot, out of `slots`.
    pub slot: i64,
    pub slots: i64,
    /// The moment, in Unix seconds.
    pub due: i64,
    /// Seconds until the slot comes round again.
    pub period: i64,
    pub region: String,
    /// The condition being read, of the two that make a project inactive.
    #[serde(default)]
    pub pass: usize,
    /// The last project read, empty at the start of a pass: its sequence when those are integers,
    /// otherwise its ID.
    #[serde(default)]
    pub cursor: String,
    #[serde(default)]
    pub cohort: Cohort,
}

/// The projects a message covers. The scheduler publishes active ones to the deletes queue itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cohort {
    #[default]
    Inactive,
}

impl Message {
    /// The message in `payload`, or why no retry could make it one.
    pub fn parse(payload: &Value) -> Result<Self, String> {
        let message = Self::deserialize(payload).map_err(|error| format!("Invalid maintenance message: {error}"))?;
        if message.slots < 1 || message.period < 1 || message.region.is_empty() {
            return Err("Maintenance message needs positive slots and period and a region".to_owned());
        }
        Ok(message)
    }
}

/// The queues a sweep works with.
pub trait Queues {
    /// Seconds the oldest message of the deletes queue has waited.
    async fn age(&self) -> Result<u64, BoxError>;
    /// Publishes a project's maintenance to the deletes queue.
    async fn delete(&self, message: &Value) -> Result<(), BoxError>;
    /// Publishes a slot to the maintenance queue again.
    async fn defer(&self, message: &Message) -> Result<(), BoxError>;
}

/// How a sweep ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Every project of the slot was published.
    Swept { projects: u64 },
    /// The deletes queue's oldest message had waited `age` seconds: the rest was sent again.
    Deferred { projects: u64, age: u64 },
    /// The slot has come round again since the message was due.
    Superseded,
}

pub struct Sweep<Q, C> {
    database: Database,
    /// Whether the database numbers its documents, rather than naming them.
    numbered: bool,
    queues: Q,
    clock: C,
}

impl<Q: Queues, C: Clock> Sweep<Q, C> {
    pub fn new(database: Database, queues: Q, clock: C) -> Self {
        let numbered = database.id_attribute_type() == ColumnType::Integer;
        Self { database, numbered, queues, clock }
    }

    pub async fn run(&self, message: &Message) -> Result<Outcome, BoxError> {
        if self.clock.now().unix_timestamp() - message.due > message.period {
            return Ok(Outcome::Superseded);
        }
        // From the due moment, so a late sweep covers what an on-time one would have.
        let cutoff = (OffsetDateTime::from_unix_timestamp(message.due)? - INACTIVITY)
            .format(format_description!("[year]-[month]-[day] [hour]:[minute]:[second].[subsecond digits:3]"))?;
        let passes = [Query::less_than("accessedAt", cutoff.as_str()), Query::is_null("accessedAt")];
        let mut projects = 0;
        let deferred = if self.numbered {
            self.blocks(message, &passes, &mut projects).await?
        } else {
            self.pages(message, &passes, &mut projects).await?
        };
        Ok(match deferred {
            Some(age) => Outcome::Deferred { projects, age },
            None => Outcome::Swept { projects },
        })
    }

    async fn blocks(&self, message: &Message, passes: &[Query], published: &mut u64) -> Result<Option<u64>, BoxError> {
        let newest = [Query::order_desc("$sequence", None), Query::select(["$sequence"]), Query::limit(1)];
        let newest = self.find(newest.to_vec()).await?;
        let Some(newest) = newest.first() else { return Ok(None) };
        let last = sequence(newest).parse::<i64>()? / BLOCK;

        // The first block the slot owns past the cursor.
        let cursor: i64 = message.cursor.parse().unwrap_or(0);
        let next = (cursor + 1) / BLOCK;
        let first = next + (message.slot - next).rem_euclid(message.slots);
        for block in (first..=last).step_by(usize::try_from(message.slots)?) {
            let start = block * BLOCK;
            let projects = self
                .find(vec![
                    Query::equal("region", [message.region.as_str()]),
                    Query::or(passes.to_vec()),
                    Query::between("$sequence", start.max(1), start + BLOCK - 1),
                    Query::select(ATTRIBUTES),
                    Query::limit(BLOCK),
                ])
                .await?;
            if projects.is_empty() {
                continue;
            }
            if let Some(age) = self.deferred(message, 0, (start - 1).max(0).to_string()).await? {
                return Ok(Some(age));
            }
            self.publish(projects.iter(), published).await?;
        }
        Ok(None)
    }

    async fn pages(&self, message: &Message, passes: &[Query], published: &mut u64) -> Result<Option<u64>, BoxError> {
        for (pass, condition) in passes.iter().enumerate().skip(message.pass) {
            // A cursor whose project has been deleted since starts its pass over.
            let mut after = match message.cursor.as_str() {
                cursor if pass == message.pass && !cursor.is_empty() => {
                    let queries = vec![Query::equal("$id", [cursor]), Query::select(["$id", "$sequence"])];
                    self.find(queries).await?.pop()
                }
                _ => None,
            };
            loop {
                let mut queries = vec![
                    Query::equal("region", [message.region.as_str()]),
                    condition.clone(),
                    Query::order_asc("$sequence", None),
                    Query::select(ATTRIBUTES),
                    Query::limit(PAGE as i64),
                ];
                queries.extend(after.as_ref().map(Query::cursor_after));
                let mut projects = self.find(queries).await?;

                let owned: Vec<_> = projects
                    .iter()
                    .filter(|project| i64::from(crc32(project.id().as_bytes())) % message.slots == message.slot)
                    .collect();
                if !owned.is_empty() {
                    let cursor = after.as_ref().map_or("", |project| project.id()).to_owned();
                    if let Some(age) = self.deferred(message, pass, cursor).await? {
                        return Ok(Some(age));
                    }
                    self.publish(owned.into_iter(), published).await?;
                }
                if projects.len() < PAGE {
                    break;
                }
                after = projects.pop();
            }
        }
        Ok(None)
    }

    async fn find(&self, queries: Vec<Query>) -> Result<Vec<Document>, BoxError> {
        Ok(self.database.find("projects", queries, PermissionType::Read).await?)
    }

    /// Waits once for a deletes queue that is behind. If it still is, sends the slot again to resume
    /// at `cursor` and returns how long the queue's oldest message has waited.
    async fn deferred(&self, message: &Message, pass: usize, cursor: String) -> Result<Option<u64>, BoxError> {
        let mut age = self.queues.age().await?;
        if age >= LAG {
            self.clock.sleep(WAIT).await;
            age = self.queues.age().await?;
        }
        if age < LAG {
            return Ok(None);
        }
        self.queues.defer(&Message { pass, cursor, ..message.clone() }).await?;
        Ok(Some(age))
    }

    async fn publish<'a>(
        &self,
        projects: impl Iterator<Item = &'a Document>,
        published: &mut u64,
    ) -> Result<(), BoxError> {
        for project in projects {
            self.queues.delete(&delete(project)).await?;
            *published += 1;
        }
        Ok(())
    }
}

fn sequence(project: &Document) -> String {
    project.sequence().map(to_text).unwrap_or_default()
}

/// `Appwrite\Event\Message\Delete` for a project's maintenance. An empty attribute is left out.
fn delete(project: &Document) -> Value {
    let attributes = ATTRIBUTES.iter().filter_map(|name| {
        let value = project.get(name).map(to_text).filter(|value| !value.is_empty())?;
        // Stored without its zone, which the deletes worker expects.
        let value = if *name == "$createdAt" { format_tz(Some(&value)).unwrap_or(value) } else { value };
        Some(((*name).to_owned(), Value::String(value)))
    });
    json!({
        "project": attributes.collect::<serde_json::Map<_, _>>(),
        "type": "maintenance",
        "document": null,
        "resource": null,
        "resourceType": null,
        "datetime": null,
    })
}

/// PHP's `crc32()`.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg()))
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::time::Duration;

    use serde_json::{Value, json};
    use time::OffsetDateTime;
    use time::format_description::well_known::Rfc3339;
    use time::macros::datetime;
    use utopia_cache::Cache;
    use utopia_database::adapter::memory::Memory;
    use utopia_database::attribute::Attribute;
    use utopia_database::collection::Collection;
    use utopia_database::value::Array;
    use utopia_database::{Database, Document, Value as DatabaseValue};
    use utopia_schedule::{BoxError, Clock, TestClock};

    use super::{BLOCK, INACTIVITY, LAG, Message, Outcome, Queues, Sweep, crc32};

    const START: OffsetDateTime = datetime!(2026-03-02 00:00:00 UTC);
    const SECOND: time::Duration = time::Duration::SECOND;
    const DAY: time::Duration = time::Duration::DAY;
    /// Slots of five minutes in a cycle.
    const SLOTS: i64 = 48;
    const EVERY: i64 = 300;

    type Project = (String, i64, Option<OffsetDateTime>, &'static str);

    fn old(sequence: i64) -> Project {
        (format!("old-{sequence}"), sequence, Some(START - 60 * DAY), "east")
    }

    fn never(sequence: i64) -> Project {
        (format!("never-{sequence}"), sequence, None, "east")
    }

    async fn database(projects: &[Project]) -> Database {
        let database = Database::new(Arc::new(Memory::new()), Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None))));
        database.set_database("appwrite").set_namespace("_console");
        crate::configure(&database);
        database.create(None).await.unwrap();
        let attributes = vec![
            Attribute::string("region", 64),
            Attribute::datetime("accessedAt"),
            Attribute::string("teamId", 64),
            Attribute::string("teamInternalId", 64),
            Attribute::string("database", 256),
            // Decoding it would need a filter only the API has.
            Attribute::string("platforms", 64).filters(["subQueryPlatforms"]),
        ];
        let collection =
            Collection::create("projects", "projects", attributes, Vec::new(), None, false, Array::new()).unwrap();
        database.create_collection(collection).await.unwrap();
        database.set_preserve_dates(true);
        for (id, sequence, accessed, region) in projects {
            let mut project = Document::empty();
            let sequence = sequence.to_string();
            for (name, value) in [
                ("$id", id.as_str()),
                ("$sequence", &sequence),
                ("$createdAt", "2025-01-02T03:04:05.678+00:00"),
                ("region", region),
                ("teamId", "team"),
                ("teamInternalId", "1"),
                ("database", "database_db_east"),
            ] {
                project.put(name, DatabaseValue::from(value));
            }
            let accessed = accessed.map(|at| at.format(&Rfc3339).unwrap());
            project.put("accessedAt", accessed.map_or(DatabaseValue::Null, |at| DatabaseValue::from(at.as_str())));
            database.create_document("projects", project).await.unwrap();
        }
        database
    }

    /// Queues that answer `ages` in turn, the last one from then on, and take `room` messages.
    struct Fake {
        ages: RefCell<Vec<u64>>,
        room: usize,
        deletes: RefCell<Vec<Value>>,
        deferred: RefCell<Vec<Message>>,
    }

    impl Fake {
        fn aged(ages: &[u64]) -> Self {
            let ages = RefCell::new(ages.iter().rev().copied().collect());
            Self { ages, room: usize::MAX, deletes: RefCell::default(), deferred: RefCell::default() }
        }

        fn keeping_up() -> Self {
            Self::aged(&[0])
        }

        fn room(mut self, room: usize) -> Self {
            self.room = room;
            self
        }

        fn published(&self) -> Vec<String> {
            let deletes = self.deletes.borrow();
            deletes.iter().map(|message| message["project"]["$id"].as_str().unwrap().to_owned()).collect()
        }

        fn take(&self) -> Result<(), BoxError> {
            let taken = self.deletes.borrow().len() + self.deferred.borrow().len();
            if taken < self.room { Ok(()) } else { Err("queue unavailable".into()) }
        }
    }

    impl Queues for Fake {
        async fn age(&self) -> Result<u64, BoxError> {
            let mut ages = self.ages.borrow_mut();
            Ok(if ages.len() > 1 { ages.pop().unwrap() } else { ages[0] })
        }

        async fn delete(&self, message: &Value) -> Result<(), BoxError> {
            self.take()?;
            self.deletes.borrow_mut().push(message.clone());
            Ok(())
        }

        async fn defer(&self, message: &Message) -> Result<(), BoxError> {
            self.take()?;
            self.deferred.borrow_mut().push(message.clone());
            Ok(())
        }
    }

    async fn sweep(projects: &[Project], now: OffsetDateTime, queues: Fake) -> Sweep<Fake, TestClock> {
        Sweep::new(database(projects).await, queues, TestClock::new(now))
    }

    fn slot(due: OffsetDateTime) -> i64 {
        due.unix_timestamp() / EVERY % SLOTS
    }

    fn message(due: OffsetDateTime) -> Message {
        Message {
            slot: slot(due),
            slots: SLOTS,
            due: due.unix_timestamp(),
            period: SLOTS * EVERY,
            region: "east".to_owned(),
            pass: 0,
            cursor: String::new(),
            cohort: super::Cohort::Inactive,
        }
    }

    /// One slot that owns every project.
    fn whole(pass: usize, cursor: &str) -> Message {
        Message { slot: 0, slots: 1, pass, cursor: cursor.to_owned(), ..message(START) }
    }

    fn sorted(mut ids: Vec<String>) -> Vec<String> {
        ids.sort_unstable();
        ids
    }

    fn ids(projects: &[Project]) -> Vec<String> {
        projects.iter().map(|(id, ..)| id.clone()).collect()
    }

    /// Sweeps every slot of a cycle at its moment. Each inactive project must be published once, by
    /// the slot `owner` names, whatever its last access: recent, exactly at that slot's cutoff, a
    /// second before it, long ago or never.
    async fn reaches_each_inactive_project_once(numbered: bool, owner: impl Fn(&str, i64) -> i64) {
        let due = |slot_: i64| START + time::Duration::seconds(EVERY * (slot_ - slot(START)).rem_euclid(SLOTS));
        let mut projects = Vec::new();
        let mut expected = Vec::new();
        for index in 0..240 {
            // Blocks past the last slot wrap round.
            let sequence = 1 + index * 101;
            let kind = ["recent", "old", "never", "edge", "stale", "elsewhere"][index as usize % 6];
            let id = format!("{kind}-{sequence}");
            let due = due(owner(&id, sequence));
            let cutoff = due - INACTIVITY;
            let (accessed, region) = match kind {
                "recent" => (Some(START - DAY), "east"),
                "old" => (Some(START - 40 * DAY), "east"),
                "never" => (None, "east"),
                "edge" => (Some(cutoff), "east"),
                "stale" => (Some(cutoff - SECOND), "east"),
                _ => (None, "west"),
            };
            if ["old", "never", "stale"].contains(&kind) {
                expected.push((due.unix_timestamp(), id.clone()));
            }
            projects.push((id, sequence, accessed, region));
        }

        let mut sweep = sweep(&projects, START, Fake::keeping_up()).await;
        sweep.numbered = numbered;
        let mut reached = Vec::new();
        for _ in 0..SLOTS {
            let now = sweep.clock.now();
            sweep.run(&message(now)).await.unwrap();
            reached.extend(sweep.queues.published().into_iter().map(|id| (now.unix_timestamp(), id)));
            sweep.queues.deletes.borrow_mut().clear();
            sweep.clock.advance(Duration::from_secs(EVERY.unsigned_abs()));
        }
        expected.sort_unstable();
        reached.sort_unstable();
        assert_eq!(reached, expected);
    }

    #[tokio::test]
    async fn a_cycle_reaches_each_inactive_project_once_by_block() {
        reaches_each_inactive_project_once(true, |_, sequence| sequence / BLOCK % SLOTS).await;
    }

    #[tokio::test]
    async fn a_cycle_reaches_each_inactive_project_once_by_hash() {
        reaches_each_inactive_project_once(false, |id, _| i64::from(crc32(id.as_bytes())) % SLOTS).await;
    }

    #[test]
    fn an_id_hashes_as_in_php() {
        // php -r 'echo crc32("123456789");'
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[tokio::test]
    async fn a_late_sweep_takes_its_cutoff_from_the_due_moment() {
        let base = slot(START) * BLOCK;
        // Inactive by the time of the sweep, though not when it was due.
        let recent = ("recent".to_owned(), base + 1, Some(START - INACTIVITY + 3600 * SECOND), "east");
        let sweep = sweep(&[recent, old(base + 2)], START + 3 * 3600 * SECOND, Fake::keeping_up()).await;

        assert_eq!(sweep.run(&message(START)).await.unwrap(), Outcome::Swept { projects: 1 });
        assert_eq!(sweep.queues.published(), [old(base + 2).0]);
    }

    #[tokio::test]
    async fn a_message_is_what_the_deletes_worker_reads() {
        let sweep = sweep(&[old(7)], START, Fake::keeping_up()).await;
        sweep.run(&whole(0, "")).await.unwrap();

        let expected = json!({
            "project": {
                "$id": "old-7",
                "$sequence": "7",
                "$createdAt": "2025-01-02T03:04:05.678+00:00",
                "teamId": "team",
                "teamInternalId": "1",
                "region": "east",
                "database": "database_db_east",
            },
            "type": "maintenance",
            "document": null,
            "resource": null,
            "resourceType": null,
            "datetime": null,
        });
        assert_eq!(*sweep.queues.deletes.borrow(), [expected]);
    }

    /// Three blocks of the slot due at [`START`], three projects each.
    fn blocks() -> Vec<Project> {
        let slot = slot(START);
        let blocks = [slot, slot + SLOTS, slot + 2 * SLOTS];
        blocks.iter().flat_map(|block| (1..=3).map(move |offset| old(block * BLOCK + offset))).collect()
    }

    #[tokio::test]
    async fn a_queue_that_stays_behind_defers_the_block_and_the_message_resumes_there() {
        let projects = blocks();
        // Keeps up for the first block only.
        let sweep = sweep(&projects, START, Fake::aged(&[0, LAG])).await;

        let outcome = sweep.run(&message(START)).await.unwrap();
        assert_eq!(outcome, Outcome::Deferred { projects: 3, age: LAG });
        assert_eq!(sweep.clock.now(), START + 10 * SECOND);
        let cursor = ((slot(START) + SLOTS) * BLOCK - 1).to_string();
        assert_eq!(*sweep.queues.deferred.borrow(), [Message { cursor, ..message(START) }]);

        let resume = sweep.queues.deferred.take().remove(0);
        sweep.queues.ages.replace(vec![0]);
        assert_eq!(sweep.run(&resume).await.unwrap(), Outcome::Swept { projects: 6 });
        assert_eq!(sorted(sweep.queues.published()), sorted(ids(&projects)));
    }

    #[tokio::test]
    async fn a_queue_that_catches_up_within_the_wait_does_not_defer() {
        let sweep = sweep(&blocks(), START, Fake::aged(&[LAG, LAG - 1])).await;

        assert_eq!(sweep.run(&message(START)).await.unwrap(), Outcome::Swept { projects: 9 });
        assert_eq!(sweep.clock.now(), START + 10 * SECOND);
        assert!(sweep.queues.deferred.borrow().is_empty());
    }

    #[tokio::test]
    async fn pages_resume_after_their_cursor_within_their_pass() {
        // Interleaved: some never accessed have lower sequences than an old one's cursor.
        let projects: Vec<Project> = (1..=20).map(|n| if n % 2 == 1 { old(n) } else { never(n) }).collect();
        let mut sweep = sweep(&projects, START, Fake::keeping_up()).await;
        sweep.numbered = false;

        sweep.run(&whole(0, "old-11")).await.unwrap();
        let rest = projects.iter().filter(|(id, sequence, ..)| id.starts_with("never") || *sequence > 11);
        assert_eq!(sorted(sweep.queues.published()), sorted(rest.map(|(id, ..)| id.clone()).collect()));

        sweep.queues.deletes.borrow_mut().clear();
        sweep.run(&whole(1, "never-16")).await.unwrap();
        assert_eq!(sweep.queues.published(), ["never-18", "never-20"]);

        // A cursor deleted since starts its pass over.
        sweep.queues.deletes.borrow_mut().clear();
        assert_eq!(sweep.run(&whole(1, "gone")).await.unwrap(), Outcome::Swept { projects: 10 });
    }

    #[tokio::test]
    async fn pages_defer_with_their_pass_and_the_last_project_read() {
        let projects: Vec<Project> = (1..=1001).map(old).chain([never(2000)]).collect();
        let mut sweep = sweep(&projects, START, Fake::aged(&[0, LAG])).await;
        sweep.numbered = false;

        let outcome = sweep.run(&whole(0, "")).await.unwrap();
        assert_eq!(outcome, Outcome::Deferred { projects: 1000, age: LAG });
        assert_eq!(*sweep.queues.deferred.borrow(), [whole(0, "old-1000")]);

        sweep.queues.ages.replace(vec![LAG]);
        sweep.run(&whole(1, "")).await.unwrap();
        assert_eq!(sweep.queues.deferred.borrow()[1], whole(1, ""));
    }

    #[tokio::test]
    async fn a_refused_message_ends_the_sweep() {
        let refused = sweep(&blocks(), START, Fake::keeping_up().room(2)).await;
        assert_eq!(refused.run(&message(START)).await.unwrap_err().to_string(), "queue unavailable");
        assert_eq!(refused.queues.published().len(), 2);

        let undeferred = sweep(&blocks(), START, Fake::aged(&[LAG]).room(0)).await;
        assert_eq!(undeferred.run(&message(START)).await.unwrap_err().to_string(), "queue unavailable");
        assert!(undeferred.queues.published().is_empty());
    }

    #[tokio::test]
    async fn a_message_older_than_a_cycle_is_superseded() {
        let period = time::Duration::seconds(SLOTS * EVERY);
        let sweep = sweep(&blocks(), START + period, Fake::keeping_up()).await;
        assert_eq!(sweep.run(&message(START)).await.unwrap(), Outcome::Swept { projects: 9 });
        sweep.clock.advance(Duration::from_secs(1));
        assert_eq!(sweep.run(&message(START)).await.unwrap(), Outcome::Superseded);
    }

    #[test]
    fn a_message_is_what_the_scheduler_publishes() {
        let payload = json!({
            "slot": 3, "slots": 2016, "due": 1_787_022_000, "period": 604_800, "region": "fra",
            "pass": 1, "cursor": "1299", "cohort": "inactive",
        });
        let message = Message::parse(&payload).unwrap();
        assert_eq!((message.pass, message.cursor.as_str()), (1, "1299"));
        assert_eq!(serde_json::to_value(message).unwrap(), payload);

        for (name, value) in [
            ("slots", json!(0)),
            ("period", json!(0)),
            ("region", json!("")),
            ("cohort", json!("active")),
            ("slot", Value::Null),
        ] {
            let mut payload = payload.clone();
            payload[name] = value;
            assert!(Message::parse(&payload).is_err(), "{name}");
        }
    }
}
