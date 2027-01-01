//! What an edition is told of slow answers (`Hooks::slow_answer`), over a statement a real server
//! stops.
//!
//! Needs `tests/compat/database/services.sh up`; without its MySQL the test is skipped, except in
//! CI's `database-crate` job.

mod support;

use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::database::Connections;
use appwrite_core::platform::{Answered, BoxFuture, Context, Hooks, SlowAnswer, TimedOutQuery};
use appwrite_core::shadow::Shadow;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::event::Event;
use utopia_database::hook::Transform;
use utopia_database::{Authorization, Database, Document};

const SERVER: u16 = 16307;
/// The schema Appwrite keeps its tables in.
const SCHEMA: &str = "appwrite";
const BOOKS: &str = "/v1/databases/legacy/collections/books/documents?total=false";
/// The limit every statement has here.
const LIMIT: Duration = Duration::from_millis(500);

/// Makes each list sleep past [`LIMIT`] on the server while set.
#[derive(Default)]
struct Sleeping(AtomicBool);

impl Transform for Sleeping {
    fn transform(&self, event: Event, query: String) -> utopia_database::Result<String> {
        if event != Event::DocumentFind || !self.0.load(SeqCst) {
            return Ok(query);
        }
        assert!(query.contains(" ORDER BY ") && !query.contains(" WHERE "), "{query}");
        Ok(query.replacen(" ORDER BY ", " WHERE SLEEP(3) = 0 ORDER BY ", 1))
    }
}

#[derive(Default)]
struct Recording {
    sleeping: Arc<Sleeping>,
    answers: Mutex<Vec<SlowAnswer>>,
    /// Each ended request's project and the time it held connections.
    ended: Mutex<Vec<(String, Duration)>>,
    /// The limit and the duration of each list `Hooks::query_timeout` was told of, in milliseconds.
    timeouts: Mutex<Vec<(i64, f64)>>,
}

impl Hooks for Recording {
    fn databases_db<'a>(
        &'a self,
        context: &'a mut Context,
        database: &'a Document,
    ) -> BoxFuture<'a, appwrite_core::Result<Option<Database>>> {
        Box::pin(async move {
            let dsn = database.get("database").map(utopia_database::value::to_text).unwrap_or_default();
            let opened = context.state.databases.tenant(&dsn, &context.project, context.authorization.clone())?;
            if let Some(db) = &opened {
                db.add_hook(Hook::transform(self.sleeping.clone()))?;
            }
            Ok(opened)
        })
    }

    fn query_timeout(&self, _context: &Context, query: &TimedOutQuery<'_>) {
        self.timeouts.lock().unwrap().push((query.timeout_ms, query.duration_ms));
    }

    fn slow_answer(&self, answer: SlowAnswer) {
        self.answers.lock().unwrap().push(answer);
        panic!("an edition's hook failed");
    }

    fn answered(&self, answered: &Answered<'_>) {
        let held = answered.pools.seconds().iter().map(|second| second.held()).sum();
        self.ended.lock().unwrap().push((answered.project.to_owned(), held));
        panic!("an edition's hook failed");
    }
}

fn mysql(name: &str) -> Connections {
    let connect = move || async move {
        let config = Config::mysql("127.0.0.1", SERVER).user("root").password("password");
        Ok::<_, utopia_database::Error>(Pooled::new(Sql::connect(Engine::MySql, config).await?))
    };
    let channel = utopia_pools::Channel::new();
    Connections { pool: utopia_pools::Pool::new(channel, name, 2, connect, 1.0).unwrap() }
}

/// A list the server stopped at the limit every statement has is a slow answer, though it failed
/// and took far less than 15 seconds. One its own shorter limit stopped is not, nor a quick one,
/// nor any in shadow mode. The answer is sent though the edition's hook panics.
#[utopia_async::test]
async fn an_edition_is_told_of_a_list_the_statement_limit_stopped() {
    if let Err(error) = TcpStream::connect(("127.0.0.1", SERVER)) {
        let promised = std::env::var("GITHUB_JOB").as_deref() == Ok("database-crate");
        assert!(!promised, "MySQL missing: {error}");
        eprintln!("skipping MySQL: {error}");
        return;
    }
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let server = Database::new(Arc::new(Pool::new(mysql("server").pool.clone())), cache);
    server.set_authorization(Arc::new(Authorization::new(false))).set_database(SCHEMA);
    // The schema's name is fixed, so one that exists is somebody else's, or left by a failed run.
    assert!(
        !server.exists(Some(SCHEMA)).await.unwrap(),
        "MySQL already has a database named {SCHEMA}: not touching it"
    );
    // Every database on the server: SQLite has no statement limit.
    let mut pools = support::pools("slow-answers").await;
    for (name, connections) in &mut pools {
        *connections = mysql(name);
    }
    support::seed(&pools).await;

    let key = support::key(&["documents.read"]);
    let keyed = ("x-appwrite-key", key.as_str());
    for shadow in [None, Some(Arc::new(Shadow::default()))] {
        let live = shadow.is_none();
        let hooks = Arc::new(Recording::default());
        let redis = support::fake_redis(Default::default());
        let platform = support::platform_configured(
            &pools,
            Arc::new(Memory::new()),
            redis,
            shadow,
            "self-hosted",
            hooks.clone(),
            |config| {
                config.statement_timeout = LIMIT;
                // `x-appwrite-timeout` counts in development only.
                config.development = true;
            },
        )
        .await
        .module(&appwrite_databases::Databases);

        let quick = support::get(&platform, BOOKS, &[keyed]).await;
        assert_eq!(quick.status, 200, "{}", quick.raw);
        hooks.sleeping.0.store(true, SeqCst);
        let shorter = support::get(&platform, BOOKS, &[keyed, ("x-appwrite-timeout", "100")]).await;
        assert_eq!((shorter.status, shorter.kind()), (408, "database_timeout"), "{}", shorter.raw);
        assert!(hooks.answers.lock().unwrap().is_empty(), "live {live}");

        let stopped = support::get(&platform, BOOKS, &[keyed]).await;
        assert_eq!((stopped.status, stopped.kind()), (408, "database_timeout"), "{}", stopped.raw);
        // The edition is told of both, each with the limit it ran under.
        let timeouts = std::mem::take(&mut *hooks.timeouts.lock().unwrap());
        assert_eq!(timeouts.iter().map(|(limit, _)| *limit).collect::<Vec<_>>(), [100, 500], "live {live}");
        assert!(timeouts.iter().all(|(limit, took)| *took >= *limit as f64), "{timeouts:?}");
        let ended = std::mem::take(&mut *hooks.ended.lock().unwrap());
        assert_eq!(ended.len(), if live { 3 } else { 0 }, "live {live}: {ended:?}");
        assert!(ended.iter().all(|(project, held)| project == "p1" && !held.is_zero()), "{ended:?}");
        assert!(ended.last().is_none_or(|(_, held)| *held >= LIMIT), "{ended:?}");
        let answers = std::mem::take(&mut *hooks.answers.lock().unwrap());
        assert_eq!(answers.len(), usize::from(live), "live {live}");
        for answer in answers {
            assert_eq!(answer.project.id, "p1");
            assert_eq!(answer.route, "/v1/databases/:databaseId/collections/:collectionId/documents");
            assert_eq!(answer.status, 408);
            assert!(answer.connected >= LIMIT && answer.total >= answer.connected, "{:?}", answer.connected);
        }
    }
    server.delete(Some(SCHEMA)).await.unwrap();
    support::remove_databases("slow-answers");
}
