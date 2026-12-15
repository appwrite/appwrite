//! The `scope` the databases of a request carry: the request's method and path, written into the
//! comment ahead of every statement they run (`request.php`'s `['scope' => "api.{$request->getMethod()}.{$request->getURI()}"]`).
//! The SQL-adapter metadata tests hand the metadata over directly; these go through a request,
//! so they fail when a database is opened without it.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::Result;
use appwrite_core::platform::{Context, Hooks};
use support::{Arguments, Commands, Stack, key, platform_with, pools, recording_redis, remove_databases, seed};
use utopia_cache::Memory;
use utopia_database::database::Hook;
use utopia_database::hook::Transform;
use utopia_database::{Database, Event};

const B1: &str = "/v1/databases/legacy/collections/books/documents/b1";

/// The statements a database runs, as the adapter sends them: the comments, then the SQL.
#[derive(Default)]
struct Statements(Mutex<Vec<String>>);

impl Transform for Statements {
    fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
        self.0.lock().unwrap().push(query.clone());
        Ok(query)
    }
}

/// An edition recording the statements of every project database a request opens, as Cloud's
/// change capture hooks into them.
struct Recording(Arc<Statements>);

impl Hooks for Recording {
    fn database(&self, _context: &Context, db: &Database) -> Result<()> {
        db.add_hook(Hook::transform(self.0.clone()))?;
        Ok(())
    }
}

async fn serving(test: &str) -> (Stack, Arc<Statements>) {
    let statements = Arc::new(Statements::default());
    let pools = pools(test).await;
    let seeded = seed(&pools).await;
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let platform = platform_with(
        &pools,
        Arc::new(Memory::new()),
        redis,
        None,
        "self-hosted",
        Arc::new(Recording(statements.clone())),
    )
    .await
    .module(&appwrite_databases::Databases);
    (Stack { platform, seeded, sent }, statements)
}

/// The comment lines ahead of a statement.
fn comments(statement: &str) -> Vec<&str> {
    statement.lines().take_while(|line| line.starts_with("/* ")).collect()
}

/// A read's statements all name the request they run for, next to the `host` and the `project`.
#[utopia_async::test]
async fn a_requests_statements_name_its_method_and_path() {
    let (stack, statements) = serving("scope-read").await;
    let key = key(&["documents.read"]);
    let answer = stack.get(B1, &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);

    let recorded = statements.0.lock().unwrap().clone();
    let scope = format!("/* scope: api.GET.{B1} */");
    assert!(!recorded.is_empty(), "the request ran no statement on its project database");
    for statement in &recorded {
        let lines = comments(statement);
        assert!(lines.contains(&scope.as_str()), "{statement}");
        assert!(lines.iter().any(|line| line.starts_with("/* host: ")), "{statement}");
        assert!(lines.iter().any(|line| line.starts_with("/* project: ")), "{statement}");
    }
    remove_databases("scope-read");
}

/// The method is the request's, and the query string is not part of the scope.
#[utopia_async::test]
async fn the_scope_carries_the_requests_method_and_no_query_string() {
    let (stack, statements) = serving("scope-query").await;
    let key = key(&["documents.read"]);
    let target = format!("{B1}?queries[]=%7B%22method%22%3A%22select%22%2C%22values%22%3A%5B%22title%22%5D%7D");
    let answer = stack.get(&target, &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);

    let recorded = statements.0.lock().unwrap().clone();
    let scope = format!("/* scope: api.GET.{B1} */");
    assert!(!recorded.is_empty(), "the request ran no statement on its project database");
    for statement in &recorded {
        assert!(comments(statement).contains(&scope.as_str()), "{statement}");
    }
    remove_databases("scope-query");
}
