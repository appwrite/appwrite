//! MariaDB and MySQL sort and page a text column no index can hold on its
//! first 256 characters, as `utopia-php/database` 10.6.8 does: the order, the
//! cursor's comparisons and the cursor's value are cut alike, so rows that
//! share those characters tie in both and `$sequence` settles them. Other
//! engines, and columns stored as `VARCHAR`, sort on whole values.
//!
//! A transform records each statement and stops it, so no server is needed;
//! `MariaDB-BoundedSorts` and `MySQL-BoundedSorts` of the compat cases compare
//! the rows with PHP's.

#![cfg(all(feature = "sqlite", feature = "mariadb"))]

use std::sync::{Arc, Mutex};

use utopia_database::adapter::sql::driver::{Config, Connection};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::adapter::{Adapter, Find};
use utopia_database::event::Event;
use utopia_database::hook::Transform;
use utopia_database::value::{Array, ArrayKey, Value};
use utopia_database::{Attribute, Authorization, Collection, Error, Query};
use utopia_query::{CursorDirection, OrderDirection};

const BODY: &str = "LEFT(`table_main`.`body`, 256)";

/// Records each statement and stops it.
struct Stop(Arc<Mutex<Vec<String>>>);

impl Transform for Stop {
    fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
        self.0.lock().unwrap().push(query);
        Err(Error::database("stopped"))
    }
}

/// The statement a read of `queries` runs, ordered by `order` and then `$sequence`, after or before a cursor.
async fn statement(
    engine: Engine,
    order: &str,
    direction: OrderDirection,
    cursor: Option<CursorDirection>,
    queries: Vec<Query>,
) -> String {
    let adapter = Sql::new(engine, Connection::connect(Config::memory()).await.unwrap());
    adapter.set_database("db");
    adapter.set_namespace("ns");
    let authorization = Authorization::new(true);
    authorization.disable();
    adapter.set_authorization(Arc::new(authorization));
    let seen = Arc::new(Mutex::new(Vec::new()));
    adapter.add_transform("stop", Arc::new(Stop(seen.clone())));

    let attributes = vec![Attribute::string("body", 100_000), Attribute::string("name", 128)];
    let collection = Collection::create("notes", "", attributes, vec![], None, false, Array::new()).unwrap();
    let mut options = Find {
        limit: Some(2),
        order_attributes: vec![order.to_owned(), "$sequence".to_owned()],
        order_types: vec![direction, OrderDirection::Asc],
        ..Find::default()
    };
    if let Some(cursor) = cursor {
        options.cursor.set(ArrayKey::from(order), Value::from("é".repeat(300).as_str()));
        options.cursor.set(ArrayKey::from("$sequence"), Value::Int(3));
        options.cursor_direction = cursor;
    }
    assert!(adapter.find(&collection, queries, options).await.is_err(), "the transform stops the read");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1, "one statement: {seen:?}");
    seen[0].clone()
}

#[utopia_async::test]
async fn a_long_text_column_is_sorted_and_paged_on_its_leading_characters() {
    for engine in [Engine::MariaDb, Engine::MySql] {
        let sql = statement(engine, "body", OrderDirection::Asc, Some(CursorDirection::After), vec![]).await;
        assert!(sql.contains(&format!("{BODY} > ?")), "{sql}");
        assert!(sql.contains(&format!("{BODY} = ?")), "{sql}");
        assert!(sql.contains(&format!("ORDER BY {BODY} ASC, `table_main`.`_id` ASC")), "{sql}");

        let sql = statement(engine, "body", OrderDirection::Asc, Some(CursorDirection::Before), vec![]).await;
        assert!(sql.contains(&format!("{BODY} < ?")), "{sql}");
        assert!(sql.contains(&format!("ORDER BY {BODY} DESC, `table_main`.`_id` DESC")), "{sql}");
    }
}

#[utopia_async::test]
async fn other_columns_engines_and_distinct_reads_sort_on_whole_values() {
    let after = Some(CursorDirection::After);
    for engine in [Engine::MariaDb, Engine::MySql] {
        // `name` is a `VARCHAR`.
        let sql = statement(engine, "name", OrderDirection::Desc, after, vec![]).await;
        assert!(!sql.contains("LEFT("), "{sql}");
        // A distinct row has no `$sequence` to settle a tie.
        let queries = vec![Query::distinct(), Query::select(vec!["body"])];
        let sql = statement(engine, "body", OrderDirection::Asc, None, queries).await;
        assert!(!sql.contains("LEFT("), "{sql}");
    }
    for engine in [Engine::Postgres, Engine::Sqlite] {
        let sql = statement(engine, "body", OrderDirection::Asc, after, vec![]).await;
        assert!(!sql.contains("LEFT("), "{engine:?}: {sql}");
    }
}
