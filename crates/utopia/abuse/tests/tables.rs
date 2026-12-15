//! The TablesDB store against an in-memory fake of the [`Tables`] client: the cases of
//! `packages/abuse/tests/TablesDBTest.php` (with its `RacingTablesDBClient` and
//! `SetupTablesDBClient`), ported, plus the setup-repair, race and error paths of
//! `Utopia\Abuse\Adapter\TimeLimit\Appwrite\TablesDB`.
//!
//! The fake keeps a database, its tables, the `Abuse` table's columns and indexes, and its rows
//! (unique on key and time, like the `unique1` index). It answers with the API's error types,
//! enforces the `max` and `min` of increments and decrements, records every call, and can fail
//! a call with an injected error, report columns or indexes pending, hide rows from lookups (a
//! create race lost to another request) and run a competing request just before an increment.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use utopia_abuse::time_limit::{
    COLUMNS, Column, DATABASE_NAME, INDEXES, Index, Row, Store, TABLE_ID, TABLE_LOCK, TABLE_NAME, Tables, TablesDb,
};
use utopia_abuse::{Adapter, Error, Result, TimeLimit, Verdict};

/// The database every test counts in.
const DB: &str = "abuse";

/// A window start: a multiple of 3600, so also of 60.
const T: i64 = 1_699_999_200;

/// [`T`] as the store writes it.
const T_TIME: &str = "2023-11-14 22:00:00.000";

/// How many rows one `deleteRows` call deletes, small so that cleanup has to loop.
const DELETE_BATCH: usize = 2;

type Race = Pin<Box<dyn Future<Output = ()> + Send>>;

/// What the fake backend holds and how it misbehaves.
#[derive(Default)]
struct State {
    /// Every call, as `method arg...`.
    calls: Vec<String>,
    database: bool,
    tables: BTreeSet<String>,
    /// The `Abuse` table's columns and indexes, inline or added one by one.
    columns: Vec<Column>,
    indexes: Vec<Index>,
    /// The tables created, with the columns and indexes sent inline.
    created_tables: Vec<(String, String, Vec<Column>, Vec<Index>)>,
    /// How many more `pending` polls of columns (`[0]`) and indexes (`[1]`) report one pending.
    pending: [usize; 2],
    rows: Vec<Row>,
    next_id: usize,
    /// How many more `find_row` calls miss a row that exists.
    hidden_finds: usize,
    /// Errors to fail the next call of a method with: `(method, error type)`, each used once.
    failures: Vec<(&'static str, &'static str)>,
    /// A request run just before the next increment reaches the backend.
    race: Option<Race>,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<State>>);

fn appwrite(kind: &str) -> Error {
    Error::Appwrite { message: format!("fake: {kind}"), code: 400, kind: kind.into() }
}

fn kind(e: &Error) -> &str {
    match e {
        Error::Appwrite { kind, .. } => kind,
        other => panic!("not an Appwrite error: {other:?}"),
    }
}

impl Fake {
    /// A database with the `Abuse` table set up but no lock table.
    fn with_table() -> Self {
        let fake = Fake::default();
        fake.with(|s| {
            s.database = true;
            s.tables.insert(TABLE_ID.into());
            s.columns = COLUMNS.to_vec();
            s.indexes = INDEXES.to_vec();
        });
        fake
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.0.lock().unwrap())
    }

    fn fail(&self, method: &'static str, kind: &'static str) {
        self.with(|s| s.failures.push((method, kind)));
    }

    fn calls(&self) -> Vec<String> {
        self.with(|s| s.calls.clone())
    }

    fn rows(&self) -> Vec<Row> {
        self.with(|s| s.rows.clone())
    }

    fn insert(&self, key: &str, time: &str, count: i64) -> String {
        self.with(|s| s.insert(key, time, count))
    }

    fn count_of(&self, key: &str, time: &str) -> Option<i64> {
        self.with(|s| s.rows.iter().find(|r| r.key == key && r.time == time).map(|r| r.count))
    }

    /// Records the call and fails it with an injected error, if one is waiting for `method`.
    fn enter(&self, database: &str, method: &'static str, call: String) -> Result<()> {
        assert_eq!(database, DB, "{call} in another database");
        self.with(|s| {
            s.calls.push(call);
            match s.failures.iter().position(|(m, _)| *m == method) {
                Some(i) => Err(appwrite(s.failures.remove(i).1)),
                None => Ok(()),
            }
        })
    }
}

impl State {
    fn insert(&mut self, key: &str, time: &str, count: i64) -> String {
        self.next_id += 1;
        let id = format!("row{}", self.next_id);
        self.rows.push(Row { id: id.clone(), key: key.into(), time: time.into(), count });
        id
    }

    fn row(&mut self, id: &str) -> Result<&mut Row> {
        self.rows.iter_mut().find(|r| r.id == id).ok_or_else(|| appwrite("row_not_found"))
    }

    fn abuse_table(&self) -> Result<()> {
        if self.tables.contains(TABLE_ID) { Ok(()) } else { Err(appwrite("table_not_found")) }
    }
}

impl Tables for Fake {
    async fn get_table(&self, database: &str, table: &str) -> Result<()> {
        self.enter(database, "get_table", format!("get_table {table}"))?;
        self.with(|s| match (s.database, s.tables.contains(table)) {
            (false, _) => Err(appwrite("database_not_found")),
            (true, false) => Err(appwrite("table_not_found")),
            (true, true) => Ok(()),
        })
    }

    async fn create_database(&self, database: &str, name: &str) -> Result<()> {
        self.enter(database, "create_database", format!("create_database {name}"))?;
        self.with(|s| {
            if s.database {
                return Err(appwrite("database_already_exists"));
            }
            s.database = true;
            Ok(())
        })
    }

    async fn create_table(
        &self,
        database: &str,
        table: &str,
        name: &str,
        columns: &[Column],
        indexes: &[Index],
    ) -> Result<()> {
        self.enter(database, "create_table", format!("create_table {table}"))?;
        self.with(|s| {
            if !s.database {
                return Err(appwrite("database_not_found"));
            }
            if !s.tables.insert(table.into()) {
                return Err(appwrite("table_already_exists"));
            }
            s.created_tables.push((table.into(), name.into(), columns.to_vec(), indexes.to_vec()));
            if table == TABLE_ID {
                s.columns = columns.to_vec();
                s.indexes = indexes.to_vec();
            }
            Ok(())
        })
    }

    async fn create_column(&self, database: &str, table: &str, column: &Column) -> Result<()> {
        assert_eq!(table, TABLE_ID);
        self.enter(database, "create_column", format!("create_column {} {}", column.kind, column.key))?;
        self.with(|s| {
            s.abuse_table()?;
            if s.columns.iter().any(|c| c.key == column.key) {
                return Err(appwrite("column_already_exists"));
            }
            s.columns.push(*column);
            Ok(())
        })
    }

    async fn create_index(&self, database: &str, table: &str, index: &Index) -> Result<()> {
        assert_eq!(table, TABLE_ID);
        self.enter(database, "create_index", format!("create_index {} {}", index.kind, index.key))?;
        self.with(|s| {
            s.abuse_table()?;
            if s.indexes.iter().any(|i| i.key == index.key) {
                return Err(appwrite("index_already_exists"));
            }
            if let Some(missing) = index.columns.iter().find(|c| !s.columns.iter().any(|col| col.key == **c)) {
                return Err(appwrite(&format!("column_not_found {missing}")));
            }
            s.indexes.push(*index);
            Ok(())
        })
    }

    async fn pending(&self, database: &str, table: &str, indexes: bool) -> Result<usize> {
        assert_eq!(table, TABLE_ID);
        let what = if indexes { "indexes" } else { "columns" };
        self.enter(database, "pending", format!("pending {what}"))?;
        self.with(|s| {
            s.abuse_table()?;
            let left = &mut s.pending[usize::from(indexes)];
            if *left == 0 {
                return Ok(0);
            }
            *left -= 1;
            Ok(1)
        })
    }

    async fn find_row(&self, database: &str, key: &str, time: &str) -> Result<Option<Row>> {
        self.enter(database, "find_row", format!("find_row {key} {time}"))?;
        self.with(|s| {
            if s.hidden_finds > 0 {
                s.hidden_finds -= 1;
                return Ok(None);
            }
            Ok(s.rows.iter().find(|r| r.key == key && r.time == time).cloned())
        })
    }

    async fn create_row(&self, database: &str, key: &str, time: &str, count: i64) -> Result<()> {
        self.enter(database, "create_row", format!("create_row {key} {time} {count}"))?;
        self.with(|s| {
            if s.rows.iter().any(|r| r.key == key && r.time == time) {
                return Err(appwrite("row_already_exists"));
            }
            s.insert(key, time, count);
            Ok(())
        })
    }

    async fn increment(&self, database: &str, id: &str, max: Option<i64>) -> Result<Row> {
        let race = self.with(|s| s.race.take());
        if let Some(race) = race {
            race.await;
        }
        self.enter(database, "increment", format!("increment {id} {max:?}"))?;
        self.with(|s| {
            let row = s.row(id)?;
            if max.is_some_and(|max| row.count + 1 > max) {
                return Err(appwrite("column_limit_exceeded"));
            }
            row.count += 1;
            Ok(row.clone())
        })
    }

    async fn decrement(&self, database: &str, id: &str, min: Option<i64>) -> Result<()> {
        self.enter(database, "decrement", format!("decrement {id} {min:?}"))?;
        self.with(|s| {
            let row = s.row(id)?;
            if min.is_some_and(|min| row.count - 1 < min) {
                return Err(appwrite("column_limit_exceeded"));
            }
            row.count -= 1;
            Ok(())
        })
    }

    async fn update_row(&self, database: &str, id: &str, count: i64) -> Result<()> {
        self.enter(database, "update_row", format!("update_row {id} {count}"))?;
        self.with(|s| {
            s.row(id)?.count = count;
            Ok(())
        })
    }

    async fn list_rows(&self, database: &str, offset: Option<i64>, limit: Option<i64>) -> Result<Vec<Row>> {
        self.enter(database, "list_rows", format!("list_rows {offset:?} {limit:?}"))?;
        self.with(|s| {
            let offset = usize::try_from(offset.unwrap_or(0)).unwrap();
            let limit = limit.map_or(usize::MAX, |l| usize::try_from(l).unwrap());
            Ok(s.rows.iter().rev().skip(offset).take(limit).cloned().collect())
        })
    }

    async fn delete_rows(&self, database: &str, time: &str) -> Result<i64> {
        self.enter(database, "delete_rows", format!("delete_rows {time}"))?;
        self.with(|s| {
            let mut deleted = 0;
            s.rows.retain(|r| {
                let delete = deleted < DELETE_BATCH && r.time.as_str() < time;
                deleted += usize::from(delete);
                !delete
            });
            Ok(i64::try_from(deleted).unwrap())
        })
    }
}

fn store(fake: &Fake) -> TablesDb<Fake> {
    TablesDb::new(fake.clone(), DB)
}

fn limit(fake: &Fake, key: &str, limit: i64) -> TimeLimit<TablesDb<Fake>> {
    TimeLimit::new(key, limit, 60, store(fake)).unwrap()
}

fn rule(limit: i64) -> utopia_abuse::time_limit::Rule {
    utopia_abuse::time_limit::Rule { limit, seconds: 60 }
}

fn time(timestamp: i64) -> String {
    // The store writes windows as `Y-m-d H:i:s.v`; T is 22:00:00 on 2023-11-14 UTC.
    let minutes = (timestamp - T) / 60;
    assert!((0..60).contains(&minutes) && timestamp % 60 == 0);
    format!("2023-11-14 22:{minutes:02}:00.000")
}

// --- setup ------------------------------------------------------------------------------------

/// PHP: `testSetupCreatesTheColumnsAndIndexesWithTheTable`, on an empty backend.
#[utopia_async::test]
async fn setup_on_an_empty_backend_creates_the_table_with_inline_columns_and_indexes() {
    let fake = Fake::default();

    store(&fake).setup().await.unwrap();

    // Inline columns and indexes come back available, so none are created one by one or polled.
    assert_eq!(
        fake.calls(),
        [
            "get_table lock".to_string(),
            format!("create_database {DATABASE_NAME}"),
            format!("create_table {TABLE_ID}"),
            format!("create_table {TABLE_LOCK}"),
        ]
    );
    let created = fake.with(|s| s.created_tables.clone());
    assert_eq!(created.len(), 2);
    let (id, name, columns, indexes) = &created[0];
    assert_eq!((id.as_str(), name.as_str()), (TABLE_ID, TABLE_NAME));
    assert_eq!(columns, &COLUMNS);
    assert_eq!(indexes, &INDEXES);
    assert_eq!(created[1], (TABLE_LOCK.to_string(), TABLE_LOCK.to_string(), vec![], vec![]));
}

/// PHP: `testSetupCreatesTheColumnsAndIndexesWithTheTable`, whose client answers the database
/// creation with `database_already_exists`.
#[utopia_async::test]
async fn setup_tolerates_a_database_that_already_exists() {
    let fake = Fake::default();
    fake.with(|s| s.database = true);

    store(&fake).setup().await.unwrap();

    assert_eq!(fake.with(|s| s.tables.clone()), BTreeSet::from([TABLE_ID.to_string(), TABLE_LOCK.to_string()]));
    assert_eq!(fake.with(|s| s.columns.clone()), COLUMNS);
    assert_eq!(fake.with(|s| s.indexes.clone()), INDEXES);
    assert!(!fake.calls().iter().any(|c| c.starts_with("create_column") || c.starts_with("pending")));
}

/// The schema written inline matches PHP's `columnDefinitions()` and `indexDefinitions()`.
#[test]
fn the_schema_matches_php() {
    let columns: Vec<_> = COLUMNS.iter().map(|c| (c.key, c.kind, c.required, c.size, c.min, c.max)).collect();
    assert_eq!(
        columns,
        [
            ("key", "string", true, Some(255), None, None),
            ("time", "datetime", true, None, None, None),
            ("count", "integer", true, None, Some(0), Some(i64::MAX)),
        ]
    );
    let indexes: Vec<_> = INDEXES.iter().map(|i| (i.key, i.kind, i.columns)).collect();
    assert_eq!(indexes, [("unique1", "unique", &["key", "time"][..]), ("index2", "key", &["time"][..])]);
    assert_eq!((DATABASE_NAME, TABLE_NAME, TABLE_ID, TABLE_LOCK), ("Utopia", "abuse", "Abuse", "lock"));
}

#[utopia_async::test]
async fn setup_does_nothing_once_the_lock_table_exists() {
    let fake = Fake::with_table();
    fake.with(|s| s.tables.insert(TABLE_LOCK.into()));

    store(&fake).setup().await.unwrap();

    assert_eq!(fake.calls(), ["get_table lock"]);
}

/// PHP: `isSetupComplete()` catches any error of `getTable`, not just a missing table.
#[utopia_async::test]
async fn setup_runs_when_reading_the_lock_table_fails_for_any_reason() {
    let fake = Fake::with_table();
    fake.with(|s| s.tables.insert(TABLE_LOCK.into()));
    fake.fail("get_table", "general_server_error");

    store(&fake).setup().await.unwrap();

    assert_eq!(fake.calls()[1], format!("create_database {DATABASE_NAME}"));
}

/// PHP: `testSetupRepairsATableLeftBehindByAnEarlierRun`.
#[utopia_async::test]
async fn setup_repairs_a_table_left_behind_by_an_earlier_run() {
    let fake = Fake::default();
    fake.with(|s| {
        s.database = true;
        s.tables.insert(TABLE_ID.into());
    });

    store(&fake).setup().await.unwrap();

    // Inline definitions only apply while the table is being created, so the columns and
    // indexes of a table that already exists are added through their own calls and waited for.
    assert_eq!(
        fake.calls(),
        [
            "get_table lock",
            "create_database Utopia",
            "create_table Abuse",
            "create_column string key",
            "create_column datetime time",
            "create_column integer count",
            "pending columns",
            "create_index unique unique1",
            "create_index key index2",
            "pending indexes",
            "create_table lock",
        ]
    );
    assert_eq!(fake.with(|s| s.columns.clone()), COLUMNS);
    assert_eq!(fake.with(|s| s.indexes.clone()), INDEXES);
    let created = fake.with(|s| s.created_tables.clone());
    assert_eq!(created, [(TABLE_LOCK.to_string(), TABLE_LOCK.to_string(), vec![], vec![])]);
}

#[utopia_async::test]
async fn setup_repair_keeps_the_columns_and_indexes_that_exist() {
    let fake = Fake::default();
    fake.with(|s| {
        s.database = true;
        s.tables.insert(TABLE_ID.into());
        s.columns = vec![COLUMNS[0], COLUMNS[2]];
        s.indexes = vec![INDEXES[1]];
    });
    // Another setup created the lock table meanwhile.
    fake.with(|s| s.failures.push(("get_table", "table_not_found")));
    fake.with(|s| s.tables.insert(TABLE_LOCK.into()));

    store(&fake).setup().await.unwrap();

    let mut columns: Vec<_> = fake.with(|s| s.columns.iter().map(|c| c.key).collect());
    columns.sort_unstable();
    assert_eq!(columns, ["count", "key", "time"]);
    let mut indexes: Vec<_> = fake.with(|s| s.indexes.iter().map(|i| i.key).collect());
    indexes.sort_unstable();
    assert_eq!(indexes, ["index2", "unique1"]);
    // Every column and index is asked for; those that exist answer `*_already_exists`.
    let calls = fake.calls();
    assert_eq!(calls.iter().filter(|c| c.starts_with("create_column")).count(), 3);
    assert_eq!(calls.iter().filter(|c| c.starts_with("create_index")).count(), 2);
    assert_eq!(calls.last().unwrap(), "create_table lock");
}

#[utopia_async::test]
async fn setup_waits_until_columns_and_indexes_are_available() {
    let fake = Fake::default();
    fake.with(|s| {
        s.database = true;
        s.tables.insert(TABLE_ID.into());
        s.pending = [2, 1];
    });

    let start = std::time::Instant::now();
    store(&fake).setup().await.unwrap();

    let calls = fake.calls();
    assert_eq!(calls.iter().filter(|c| *c == "pending columns").count(), 3);
    assert_eq!(calls.iter().filter(|c| *c == "pending indexes").count(), 2);
    // Indexes are created only once every column is available, and the lock table last.
    let last_column_poll = calls.iter().rposition(|c| c == "pending columns").unwrap();
    let first_index = calls.iter().position(|c| c.starts_with("create_index")).unwrap();
    assert!(last_column_poll < first_index);
    assert_eq!(calls.last().unwrap(), "create_table lock");
    // A second between polls.
    assert!(start.elapsed() >= std::time::Duration::from_secs(3));
}

#[utopia_async::test]
async fn setup_gives_up_on_columns_still_pending_after_15_polls() {
    let fake = Fake::default();
    fake.with(|s| {
        s.database = true;
        s.tables.insert(TABLE_ID.into());
        s.pending = [usize::MAX, 0];
    });

    let error = store(&fake).setup().await.unwrap_err();

    assert!(matches!(&error, Error::Exception(m) if m == "Failed to setup columns."), "{error:?}");
    let calls = fake.calls();
    assert_eq!(calls.iter().filter(|c| *c == "pending columns").count(), 15);
    assert!(!calls.iter().any(|c| c.starts_with("create_index") || c == "create_table lock"));
    assert!(!fake.with(|s| s.tables.contains(TABLE_LOCK)));
}

#[utopia_async::test]
async fn setup_propagates_errors_it_does_not_tolerate() {
    // Each call setup makes, failing with an error other than the one it tolerates there.
    for method in ["create_database", "create_table", "create_column", "pending", "create_index"] {
        let fake = Fake::default();
        fake.with(|s| {
            s.database = true;
            s.tables.insert(TABLE_ID.into());
        });
        fake.fail(method, "general_unauthorized_scope");

        let error = store(&fake).setup().await.unwrap_err();

        assert_eq!(kind(&error), "general_unauthorized_scope", "{method}");
        assert!(!fake.with(|s| s.tables.contains(TABLE_LOCK)), "{method}: the lock table marks a finished setup");
        assert_eq!(
            fake.calls().iter().filter(|c| c.starts_with(method)).count(),
            1,
            "{method}: setup stops at the first error"
        );
    }

    // An error type tolerated at one step is not tolerated at another.
    let fake = Fake::default();
    fake.fail("create_database", "table_already_exists");
    assert_eq!(kind(&store(&fake).setup().await.unwrap_err()), "table_already_exists");
}

#[utopia_async::test]
async fn setup_tolerates_a_lock_table_another_setup_created() {
    let fake = Fake::default();
    fake.fail("get_table", "table_not_found");
    fake.with(|s| {
        s.database = true;
        s.tables.insert(TABLE_LOCK.into());
    });

    store(&fake).setup().await.unwrap();

    assert_eq!(fake.calls().last().unwrap(), "create_table lock");
    assert_eq!(fake.with(|s| s.columns.clone()), COLUMNS);
}

// --- hit --------------------------------------------------------------------------------------

#[utopia_async::test]
async fn the_first_hit_creates_the_row_with_a_count_of_one() {
    let fake = Fake::with_table();

    assert_eq!(store(&fake).hit("login", T, rule(3)).await.unwrap(), 0);

    assert_eq!(fake.rows(), [Row { id: "row1".into(), key: "login".into(), time: T_TIME.into(), count: 1 }]);
    assert_eq!(fake.calls(), [format!("find_row login {T_TIME}"), format!("create_row login {T_TIME} 1")]);
}

/// PHP: `testHitBelowTheLimitReportsTheCountBeforeIt`.
#[utopia_async::test]
async fn a_hit_below_the_limit_reports_the_count_before_it() {
    let fake = Fake::with_table();
    let id = fake.insert("login", T_TIME, 1);

    let verdict = limit(&fake, "login", 3).check_at(T).await.unwrap();

    assert!(!verdict.limited);
    assert_eq!(verdict.remaining, 1);
    assert_eq!(fake.count_of("login", T_TIME), Some(2));
    assert_eq!(fake.calls().last().unwrap(), &format!("increment {id} Some(3)"));
}

#[utopia_async::test]
async fn hits_count_up_to_the_limit_and_stop_there() {
    let fake = Fake::with_table();
    let limit = limit(&fake, "login", 3);

    let mut verdicts = Vec::new();
    for _ in 0..5 {
        verdicts.push(limit.check_at(T + 7).await.unwrap());
    }

    let reset = T + 60;
    let v = |limited, remaining| Verdict { limited, limit: 3, remaining, reset };
    assert_eq!(verdicts, [v(false, 2), v(false, 1), v(false, 0), v(true, 0), v(true, 0)]);
    assert_eq!(fake.count_of("login", T_TIME), Some(3));
    assert_eq!(limit.peek_at(T).await.unwrap(), v(true, 0));
    // Every increment is bounded at the limit; a full window is not incremented at all.
    let increments: Vec<_> = fake.calls().into_iter().filter(|c| c.starts_with("increment")).collect();
    assert_eq!(increments, ["increment row1 Some(3)", "increment row1 Some(3)"]);
}

#[utopia_async::test]
async fn an_increment_refused_at_the_limit_reports_the_limit() {
    let fake = Fake::with_table();
    fake.insert("login", T_TIME, 2);
    fake.fail("increment", "column_limit_exceeded");

    assert_eq!(store(&fake).hit("login", T, rule(3)).await.unwrap(), 3);
    assert_eq!(fake.count_of("login", T_TIME), Some(2));
}

/// PHP: `testConcurrentHitCannotTakeTheSameLastSlot`.
#[utopia_async::test]
async fn a_concurrent_hit_cannot_take_the_same_last_slot() {
    let fake = Fake::with_table();
    fake.insert("login", T_TIME, 1);
    let limit = limit(&fake, "login", 2);

    let competing = Arc::new(Mutex::new(None));
    let (other, slot) = (limit.clone(), competing.clone());
    fake.with(|s| {
        s.race = Some(Box::pin(async move {
            *slot.lock().unwrap() = Some(other.check_at(T).await.unwrap());
        }))
    });

    let result = limit.check_at(T).await.unwrap();

    let competing = competing.lock().unwrap().expect("the competing hit ran");
    assert!(!competing.limited, "the competing hit takes the last slot");
    assert!(result.limited, "the hit that lost the race is limited");
    assert_eq!(result.remaining, 0);
    assert_eq!(fake.count_of("login", T_TIME), Some(2));
}

#[utopia_async::test]
async fn a_lost_create_race_counts_on_the_row_that_won() {
    let fake = Fake::with_table();
    // Another request creates the row between this one's lookup and its create.
    fake.insert("login", T_TIME, 1);
    fake.with(|s| s.hidden_finds = 1);

    assert_eq!(store(&fake).hit("login", T, rule(3)).await.unwrap(), 1);

    assert_eq!(fake.rows().len(), 1);
    assert_eq!(fake.count_of("login", T_TIME), Some(2));
    assert_eq!(
        fake.calls(),
        [
            format!("find_row login {T_TIME}"),
            format!("create_row login {T_TIME} 1"),
            format!("find_row login {T_TIME}"),
            "increment row1 Some(3)".to_string(),
        ]
    );
}

#[utopia_async::test]
async fn a_lost_create_race_whose_row_cannot_be_found_fails() {
    let fake = Fake::with_table();
    fake.insert("login", T_TIME, 1);
    fake.with(|s| s.hidden_finds = 2);

    let error = store(&fake).hit("login", T, rule(3)).await.unwrap_err();

    assert!(matches!(&error, Error::Exception(m) if m == "Document Not Found"), "{error:?}");
    assert_eq!(fake.count_of("login", T_TIME), Some(1));
}

#[utopia_async::test]
async fn distinct_keys_and_windows_count_apart() {
    let fake = Fake::with_table();
    let store = store(&fake);

    for _ in 0..2 {
        store.hit("a", T, rule(5)).await.unwrap();
    }
    store.hit("b", T, rule(5)).await.unwrap();
    for _ in 0..3 {
        store.hit("a", T + 60, rule(5)).await.unwrap();
    }

    assert_eq!(store.count("a", T).await.unwrap(), 2);
    assert_eq!(store.count("b", T).await.unwrap(), 1);
    assert_eq!(store.count("a", T + 60).await.unwrap(), 3);
    assert_eq!(store.count("b", T + 60).await.unwrap(), 0);
    assert_eq!(fake.count_of("a", &time(T + 60)), Some(3));
    assert_eq!(fake.rows().len(), 3);
}

#[utopia_async::test]
async fn hit_propagates_errors_it_does_not_tolerate() {
    for (method, row) in [("find_row", false), ("create_row", false), ("increment", true)] {
        let fake = Fake::with_table();
        if row {
            fake.insert("login", T_TIME, 1);
        }
        fake.fail(method, "general_rate_limit_exceeded");

        let error = store(&fake).hit("login", T, rule(3)).await.unwrap_err();

        assert_eq!(kind(&error), "general_rate_limit_exceeded", "{method}");
    }

    // A create that fails for another reason is not taken for a lost race.
    let fake = Fake::with_table();
    fake.fail("create_row", "row_invalid_structure");
    assert_eq!(kind(&store(&fake).hit("login", T, rule(3)).await.unwrap_err()), "row_invalid_structure");
    assert_eq!(fake.calls().len(), 2);
}

// --- count, set, unhit ------------------------------------------------------------------------

#[utopia_async::test]
async fn count_reads_the_window_and_is_zero_without_a_row() {
    let fake = Fake::with_table();
    fake.insert("login", T_TIME, 4);
    let store = store(&fake);

    assert_eq!(store.count("login", T).await.unwrap(), 4);
    assert_eq!(store.count("login", T + 60).await.unwrap(), 0);
    assert_eq!(store.count("other", T).await.unwrap(), 0);

    fake.fail("find_row", "general_server_error");
    assert_eq!(kind(&store.count("login", T).await.unwrap_err()), "general_server_error");
}

#[utopia_async::test]
async fn set_creates_the_row_or_updates_its_count() {
    let fake = Fake::with_table();
    let store = store(&fake);

    store.set("login", T, 7, rule(10)).await.unwrap();
    assert_eq!(fake.rows(), [Row { id: "row1".into(), key: "login".into(), time: T_TIME.into(), count: 7 }]);
    assert!(!fake.calls().iter().any(|c| c.starts_with("update_row")));

    store.set("login", T, 2, rule(10)).await.unwrap();
    assert_eq!(fake.count_of("login", T_TIME), Some(2));
    assert_eq!(fake.calls().last().unwrap(), "update_row row1 2");
    assert_eq!(fake.rows().len(), 1);
}

#[utopia_async::test]
async fn reset_sets_the_window_to_zero() {
    let fake = Fake::with_table();
    let limit = limit(&fake, "login", 2);
    limit.check_at(T).await.unwrap();
    limit.check_at(T).await.unwrap();
    assert!(limit.check_at(T).await.unwrap().limited);

    limit.reset_at(T + 5).await.unwrap();

    assert_eq!(fake.count_of("login", T_TIME), Some(0));
    assert_eq!(limit.check_at(T).await.unwrap().remaining, 1);
}

#[utopia_async::test]
async fn set_after_a_lost_create_race_updates_the_row_that_won() {
    let fake = Fake::with_table();
    fake.insert("login", T_TIME, 5);
    fake.with(|s| s.hidden_finds = 1);

    store(&fake).set("login", T, 0, rule(10)).await.unwrap();

    assert_eq!(fake.rows().len(), 1);
    assert_eq!(fake.count_of("login", T_TIME), Some(0));
    assert_eq!(fake.calls().last().unwrap(), "update_row row1 0");

    let fake = Fake::with_table();
    fake.insert("login", T_TIME, 5);
    fake.with(|s| s.hidden_finds = 2);
    let error = store(&fake).set("login", T, 0, rule(10)).await.unwrap_err();
    assert!(
        matches!(&error, Error::Exception(m) if m == "Unable to find abuse tracking row after race condition handling"),
        "{error:?}"
    );
}

#[utopia_async::test]
async fn set_propagates_errors_it_does_not_tolerate() {
    for (method, row) in [("find_row", false), ("create_row", false), ("update_row", true)] {
        let fake = Fake::with_table();
        if row {
            fake.insert("login", T_TIME, 1);
        }
        fake.fail(method, "general_server_error");

        let error = store(&fake).set("login", T, 3, rule(10)).await.unwrap_err();

        assert_eq!(kind(&error), "general_server_error", "{method}");
    }
}

#[utopia_async::test]
async fn unhit_takes_one_away_and_never_goes_below_zero() {
    let fake = Fake::with_table();
    let id = fake.insert("login", T_TIME, 2);
    let store = store(&fake);

    store.unhit("login", T).await.unwrap();
    assert_eq!(fake.count_of("login", T_TIME), Some(1));
    store.unhit("login", T).await.unwrap();
    store.unhit("login", T).await.unwrap();
    assert_eq!(fake.count_of("login", T_TIME), Some(0));

    // Every decrement is bounded at zero; the one refused there is not an error.
    let decrements: Vec<_> = fake.calls().into_iter().filter(|c| c.starts_with("decrement")).collect();
    assert_eq!(decrements, vec![format!("decrement {id} Some(0)"); 3]);
}

#[utopia_async::test]
async fn unhit_without_a_row_does_nothing() {
    let fake = Fake::with_table();

    store(&fake).unhit("login", T).await.unwrap();

    assert!(fake.rows().is_empty());
    assert_eq!(fake.calls(), [format!("find_row login {T_TIME}")]);
}

#[utopia_async::test]
async fn release_gives_back_a_hit() {
    let fake = Fake::with_table();
    let limit = limit(&fake, "login", 2);
    limit.check_at(T).await.unwrap();
    limit.check_at(T).await.unwrap();

    limit.release_at(T).await.unwrap();

    assert_eq!(fake.count_of("login", T_TIME), Some(1));
    assert!(!limit.check_at(T).await.unwrap().limited);

    // A limit of 0 is off and touches no storage.
    let calls = fake.calls().len();
    let off = TimeLimit::new("login", 0, 60, store(&fake)).unwrap();
    off.release_at(T).await.unwrap();
    off.check_at(T).await.unwrap();
    assert_eq!(fake.calls().len(), calls);
}

#[utopia_async::test]
async fn unhit_propagates_errors_it_does_not_tolerate() {
    for method in ["find_row", "decrement"] {
        let fake = Fake::with_table();
        fake.insert("login", T_TIME, 1);
        fake.fail(method, "general_server_error");

        let error = store(&fake).unhit("login", T).await.unwrap_err();

        assert_eq!(kind(&error), "general_server_error", "{method}");
    }
}

// --- logs, cleanup ----------------------------------------------------------------------------

#[utopia_async::test]
async fn logs_lists_rows_newest_first_with_offset_and_limit() {
    let fake = Fake::with_table();
    let limit = limit(&fake, "a", 10);
    for i in 0..4 {
        limit.check_at(T + 60 * i).await.unwrap();
    }
    let ids = |rows: Vec<Row>| rows.into_iter().map(|r| r.id).collect::<Vec<_>>();

    assert_eq!(ids(limit.logs(None, None).await.unwrap()), ["row4", "row3", "row2", "row1"]);
    assert_eq!(ids(limit.logs(Some(1), Some(2)).await.unwrap()), ["row3", "row2"]);
    assert_eq!(ids(limit.logs(None, Some(1)).await.unwrap()), ["row4"]);
    assert_eq!(ids(limit.logs(Some(3), None).await.unwrap()), ["row1"]);
    assert!(limit.logs(Some(4), Some(25)).await.unwrap().is_empty());

    let logs = limit.logs(None, Some(1)).await.unwrap();
    assert_eq!(logs[0], Row { id: "row4".into(), key: "a".into(), time: time(T + 180), count: 1 });
    // The offset and limit reach the client as given.
    assert_eq!(fake.calls().last().unwrap(), "list_rows None Some(1)");

    fake.fail("list_rows", "general_server_error");
    assert_eq!(kind(&limit.logs(None, None).await.unwrap_err()), "general_server_error");
}

#[utopia_async::test]
async fn cleanup_deletes_rows_of_windows_before_the_timestamp() {
    let fake = Fake::with_table();
    for minute in 0..5 {
        fake.insert("a", &time(T + 60 * minute), 1);
        fake.insert("b", &time(T + 60 * minute), 1);
    }

    assert!(store(&fake).cleanup(T + 180).await.unwrap());

    // Rows before 22:03 go, the window starting at it stays.
    let mut left: Vec<_> = fake.rows().into_iter().map(|r| (r.time, r.key)).collect();
    left.sort();
    let at = |minute: i64, key: &str| (time(T + 60 * minute), key.to_string());
    assert_eq!(left, [at(3, "a"), at(3, "b"), at(4, "a"), at(4, "b")]);
    // Six rows in batches of two, then a call that deletes none.
    let deletes = fake.calls().into_iter().filter(|c| c.starts_with("delete_rows")).collect::<Vec<_>>();
    assert_eq!(deletes, vec![format!("delete_rows {}", time(T + 180)); 4]);

    // Nothing to delete: one call.
    let fake = Fake::with_table();
    assert!(store(&fake).cleanup(T).await.unwrap());
    assert_eq!(fake.calls(), [format!("delete_rows {T_TIME}")]);
}

#[utopia_async::test]
async fn cleanup_propagates_errors() {
    let fake = Fake::with_table();
    fake.insert("a", T_TIME, 1);
    fake.fail("delete_rows", "general_server_error");

    let error = store(&fake).cleanup(T + 60).await.unwrap_err();

    assert_eq!(kind(&error), "general_server_error");
    assert_eq!(fake.rows().len(), 1);
}

#[test]
fn the_client_is_reachable_from_the_store() {
    let fake = Fake::with_table();
    let store = store(&fake);
    assert!(Arc::ptr_eq(&store.tables().0, &fake.0));
}
