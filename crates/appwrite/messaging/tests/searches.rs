//! The time limit of a search in Appwrite's own lists (`Appwrite\Database\Searches`).

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::platform::{Context, Hooks};
use support::{Commands, fake_redis, get, key, platform_with, pools, remove_databases, seed};
use utopia_database::database::Hook;
use utopia_database::event::Domain;
use utopia_database::profiler::Profiler;
use utopia_database::{Database, Error, Index, Kind};

/// Ends the page of messages, or their total, as a statement over its time limit.
#[derive(Clone)]
struct TimedOut {
    page: bool,
    /// The statements of the last request.
    statements: Arc<Mutex<Option<Arc<Profiler>>>>,
}

impl TimedOut {
    /// Whether the statements the last request sent on messages have a time limit.
    fn limited(&self) -> Vec<bool> {
        let profiler = self.statements.lock().unwrap().take().unwrap();
        let statements = profiler.logs().into_iter().filter(|log| log.query.contains("_messages`"));
        statements.map(|log| log.query.contains("MAX_EXECUTION_TIME(8000)")).collect()
    }
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for TimedOut {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        match event {
            Domain::DocumentFound { collection, .. } if self.page && collection == "messages" => Err(timeout()),
            Domain::DocumentCounted { collection, .. } if !self.page && collection == "messages" => Err(timeout()),
            _ => Ok(()),
        }
    }
}

fn timeout() -> Error {
    Error::new(Kind::Timeout, "Query timed out")
}

impl Hooks for TimedOut {
    fn database(&self, _context: &Context, db: &Database) -> appwrite_core::Result<()> {
        *self.statements.lock().unwrap() = db.set_profiling(true).profiler();
        db.add_hook(Hook::lifecycle(Arc::new(self.clone())))
            .map(drop)
            .map_err(|e| appwrite_core::Error::internal(e.to_string()))
    }
}

#[utopia_async::test]
async fn a_search_over_its_time_limit_answers_as_any_other_list() {
    let pools = pools("searches").await;
    let project = seed(&pools).await.project;
    project.create_index("messages", Index::fulltext("_fulltext_search", ["search"])).await.unwrap();
    let key = key(&["messages.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    for page in [true, false] {
        let hooks = TimedOut { page, statements: Arc::default() };
        let platform = platform_with(&pools, fake_redis(Commands::default()), None, Arc::new(hooks.clone())).await;

        let search = get(&platform, "/v1/messaging/messages?search=news", &headers).await;
        let limited = hooks.limited();
        // On the same pooled connection.
        let list = get(&platform, "/v1/messaging/messages", &headers).await;

        assert_eq!((list.status, list.body["type"].as_str()), (408, Some("database_timeout")), "{}", list.body);
        assert_eq!((search.status, search.body), (list.status, list.body));
        assert_eq!(limited, vec![true; if page { 1 } else { 2 }]);
        assert_eq!(hooks.limited(), vec![false; limited.len()]);
    }
    remove_databases("searches");
}
