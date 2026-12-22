//! The pages MariaDB and MySQL read from a shared table in `$sequence`
//! order, which PHP reads with its plain statement: a page at least
//! `DEFERRED_PAGE_OFFSET` rows in reads its `_id`s first and then its rows
//! (`Sql::read_deferred_page()`), and a nearer page of the users table
//! does not read in the primary key's order (`Sql::ignore_primary_order()`).
//!
//! `shape` checks the statements a read runs, without a server: a
//! transform records each one and stops it. `parity` checks, on the compat
//! database servers (skipped when one is unreachable), that every page past
//! the threshold holds the documents a direct read of the same rows
//! returns, in the same order: both directions, both cursor directions,
//! document permissions, partial and empty last pages, another tenant's
//! rows between the tenant's, and the reads that stay direct.
#![cfg(all(feature = "sqlite", feature = "mariadb"))]

use std::sync::{Arc, Mutex};

use utopia_database::adapter::sql::driver::{Config, Connection};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::adapter::{Adapter, Find};
use utopia_database::attribute::Attribute;
use utopia_database::collection::Collection;
use utopia_database::event::Event;
use utopia_database::hook::{Permissions, Transform};
use utopia_database::permission::PermissionType;
use utopia_database::profiler::Profiler;
use utopia_database::validator::authorization::Authorization;
use utopia_database::value::{Array, ArrayKey, Str, Value};
use utopia_database::{Document, Error, Query};
use utopia_query::{CursorDirection, OrderDirection};

/// The offset reads start being deferred at.
const THRESHOLD: i64 = 1_000;

fn s(text: &str) -> Value {
    Value::Str(Str::from(text))
}

fn collection(document_security: bool) -> Collection {
    collection_named("items", document_security)
}

/// [`collection`] under the id `id`, with no index on `score` or `name`.
fn collection_named(id: &str, document_security: bool) -> Collection {
    Collection::create(
        id,
        "",
        vec![Attribute::integer("score"), Attribute::string("name", 64)],
        vec![],
        None,
        document_security,
        Array::new(),
    )
    .unwrap()
}

fn find(limit: Option<i64>, offset: Option<i64>, order: &[(&str, OrderDirection)]) -> Find {
    Find {
        limit,
        offset,
        order_attributes: order.iter().map(|(a, _)| (*a).to_owned()).collect(),
        order_types: order.iter().map(|(_, t)| *t).collect(),
        cursor: Array::new(),
        cursor_direction: CursorDirection::After,
        for_update: false,
        for_permission: PermissionType::Read,
    }
}

const SEQUENCE_ASC: &[(&str, OrderDirection)] = &[("$sequence", OrderDirection::Asc)];

mod shape {
    use super::*;

    /// Records each statement and stops it.
    struct Stop(Arc<Mutex<Vec<String>>>);

    impl Transform for Stop {
        fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
            self.0.lock().unwrap().push(query);
            Err(Error::database("stopped"))
        }
    }

    /// An adapter of `engine`'s dialect that records its statements and runs none.
    async fn adapter(engine: Engine, shared: bool) -> (Sql, Arc<Mutex<Vec<String>>>) {
        let adapter = Sql::new(engine, Connection::connect(Config::memory()).await.unwrap());
        adapter.set_database("db");
        adapter.set_namespace("ns");
        if shared {
            adapter.set_shared_tables(true);
            adapter.set_tenant(Value::Int(7));
        }
        let authorization = Authorization::new(true);
        authorization.disable();
        adapter.set_authorization(Arc::new(authorization));
        let seen = Arc::new(Mutex::new(Vec::new()));
        adapter.add_transform("stop", Arc::new(Stop(seen.clone())));
        (adapter, seen)
    }

    /// The statement `find()` runs for `queries` and `options`.
    async fn statement(engine: Engine, shared: bool, queries: Vec<Query>, options: Find) -> String {
        statement_on("items", engine, shared, queries, options).await
    }

    /// [`statement`] on the collection `id`.
    async fn statement_on(id: &str, engine: Engine, shared: bool, queries: Vec<Query>, options: Find) -> String {
        let (adapter, seen) = adapter(engine, shared).await;
        let result = adapter.find(&collection_named(id, false), queries, options).await;
        assert!(result.is_err(), "the transform stops the read");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1, "one statement: {seen:?}");
        seen[0].clone()
    }

    /// The deferred statement of a shared table, its ids read with `inner`.
    fn deferred(inner: &str, order: &str) -> String {
        format!(
            "SELECT `table_main`.* FROM (SELECT /*+ INDEX(`table_main` `_tenant_id`) */ `table_main`.`_id` AS \
             `page_id` FROM `db`.`ns_items` AS `table_main` WHERE {inner} ORDER BY `_id` {order} LIMIT ? OFFSET ?) \
             AS `page_ids` STRAIGHT_JOIN `db`.`ns_items` AS `table_main` ON `table_main`.`_id` = `page_ids`.`page_id` \
             WHERE `table_main`._tenant IN (?) ORDER BY `_id` {order}"
        )
    }

    #[utopia_async::test]
    async fn a_bulk_delete_rechecks_the_whole_batch_in_one_locking_statement() {
        for engine in [Engine::MariaDb, Engine::MySql, Engine::Postgres, Engine::Sqlite] {
            let queries = vec![Query::equal("$sequence", [1, 2]), Query::equal("$id", ["a", "b"])];
            let mut options = find(Some(2), None, SEQUENCE_ASC);
            options.for_permission = PermissionType::Delete;
            let initial = statement(engine, true, queries.clone(), options.clone()).await;
            assert!(!initial.contains("FOR UPDATE"), "{initial}");
            options.for_update = true;
            let locked = statement(engine, true, queries, options).await;
            assert_eq!(locked.contains("FOR UPDATE"), engine != Engine::Sqlite, "{locked}");
        }
    }

    #[utopia_async::test]
    async fn a_users_page_below_the_threshold_reads_its_rows_directly_without_the_primary_order() {
        for engine in [Engine::MariaDb, Engine::MySql] {
            let sql =
                statement_on("users", engine, true, vec![], find(Some(25), Some(THRESHOLD - 1), SEQUENCE_ASC)).await;
            assert_eq!(
                sql,
                "SELECT * FROM `db`.`ns_users` AS `table_main` IGNORE INDEX FOR ORDER BY (PRIMARY) WHERE \
                 `table_main`._tenant IN (?) ORDER BY `_id` ASC LIMIT ? OFFSET ?",
                "{engine:?}"
            );
        }
    }

    #[utopia_async::test]
    async fn the_primary_order_stays_open_to_other_reads() {
        let page = |order: &[(&str, OrderDirection)]| find(Some(25), Some(0), order);
        let open = |sql: &str| !sql.contains("IGNORE INDEX");
        // A table of the tenant's own, whose primary key holds its rows alone.
        let sql = statement(Engine::MariaDb, false, vec![Query::greater_than("score", 1)], page(SEQUENCE_ASC)).await;
        assert!(open(&sql), "{sql}");
        // Orders that do not lead with `$sequence`.
        let by_score = &[("score", OrderDirection::Desc), ("$sequence", OrderDirection::Asc)];
        assert!(open(&statement(Engine::MySql, true, vec![], page(by_score)).await));
        // PostgreSQL and SQLite.
        for engine in [Engine::Postgres, Engine::Sqlite] {
            let sql = statement(engine, true, vec![], page(SEQUENCE_ASC)).await;
            assert!(open(&sql), "{engine:?}: {sql}");
        }
    }

    #[utopia_async::test]
    async fn a_document_list_filtered_on_an_unindexed_attribute_runs_phps_statement() {
        // `name` has no index: the hint would walk `(_tenant, _id)` and look up every row.
        for engine in [Engine::MariaDb, Engine::MySql] {
            let sql =
                statement(engine, true, vec![Query::equal("name", ["n1"])], find(Some(25), Some(0), SEQUENCE_ASC))
                    .await;
            assert_eq!(
                sql,
                "SELECT * FROM `db`.`ns_items` AS `table_main` WHERE `name` IN (?) AND `table_main`._tenant IN (?) \
                 ORDER BY `_id` ASC LIMIT ? OFFSET ?",
                "{engine:?}"
            );
        }
    }

    #[utopia_async::test]
    async fn a_read_without_a_bound_runs_phps_statement() {
        // A relationship population reads every related row: `limit(PHP_INT_MAX)`.
        for engine in [Engine::MariaDb, Engine::MySql] {
            for limit in [Some(i64::MAX), None] {
                let sql = statement_on("users", engine, true, vec![], find(limit, Some(0), SEQUENCE_ASC)).await;
                assert!(!sql.contains("IGNORE INDEX"), "{engine:?} {limit:?}: {sql}");
            }
        }
    }

    #[utopia_async::test]
    async fn a_users_page_filtered_by_labels_keeps_the_hint() {
        // #16721's label shape, a filtered page of the shared users table (there `contains(labels, ...)`).
        for engine in [Engine::MariaDb, Engine::MySql] {
            let queries = vec![Query::equal("name", ["n1"])];
            let sql = statement_on("users", engine, true, queries, find(Some(200), Some(0), SEQUENCE_ASC)).await;
            assert!(sql.contains("FROM `db`.`ns_users` AS `table_main` IGNORE INDEX FOR ORDER BY (PRIMARY)"), "{sql}");
        }
    }

    #[utopia_async::test]
    async fn a_users_page_with_a_search_runs_phps_statement() {
        // `GET /v1/users?search=`: the engines read a search from the full-text index and sort it,
        // with or without the hint, so the page runs PHP's statement.
        let searches = [
            (Query::search("name", "n1"), "MATCH(`name`) AGAINST(? IN BOOLEAN MODE)"),
            (Query::not_search("name", "n1"), "NOT (MATCH(`name`) AGAINST(? IN BOOLEAN MODE))"),
        ];
        for engine in [Engine::MariaDb, Engine::MySql] {
            for (search, condition) in &searches {
                let queries = vec![search.clone()];
                let sql = statement_on("users", engine, true, queries, find(Some(25), Some(0), SEQUENCE_ASC)).await;
                assert_eq!(
                    sql,
                    format!(
                        "SELECT * FROM `db`.`ns_users` AS `table_main` WHERE {condition} AND `table_main`._tenant \
                         IN (?) ORDER BY `_id` ASC LIMIT ? OFFSET ?"
                    ),
                    "{engine:?}"
                );
            }
            // A search nested in a logical query, beside a filter that alone keeps the hint.
            let queries = vec![Query::or(vec![Query::search("name", "n1"), Query::equal("name", ["n2"])])];
            let sql = statement_on("users", engine, true, queries, find(Some(25), Some(0), SEQUENCE_ASC)).await;
            assert!(!sql.contains("IGNORE INDEX"), "{engine:?}: {sql}");
        }
    }

    #[utopia_async::test]
    async fn a_users_search_counts_with_phps_statement() {
        // The list's total: `count('users', $queries, APP_LIMIT_COUNT)`, as PHP's recorded statement.
        for engine in [Engine::MariaDb, Engine::MySql] {
            let (adapter, seen) = adapter(engine, true).await;
            let users = collection_named("users", false);
            let result = adapter.count(&users, vec![Query::search("name", "n1")], Some(5_000)).await;
            assert!(result.is_err(), "the transform stops the count");
            assert_eq!(
                seen.lock().unwrap().as_slice(),
                ["SELECT COUNT(1) AS `sum` FROM (SELECT 1 FROM `db`.`ns_users` AS `table_main` WHERE \
                  MATCH(`name`) AGAINST(? IN BOOLEAN MODE) AND `table_main`._tenant IN (?) LIMIT ?) AS \
                  `table_count`"],
                "{engine:?}"
            );
        }
    }

    #[utopia_async::test]
    async fn a_deep_page_reads_its_ids_from_the_tenant_index_first() {
        for engine in [Engine::MariaDb, Engine::MySql] {
            let sql = statement(engine, true, vec![], find(Some(25), Some(THRESHOLD), SEQUENCE_ASC)).await;
            assert_eq!(sql, deferred("`table_main`._tenant IN (?)", "ASC"), "{engine:?}");
        }
    }

    #[utopia_async::test]
    async fn the_ids_keep_the_cursor_and_direction_and_the_rows_keep_the_order() {
        let mut options = find(Some(25), Some(THRESHOLD), &[("$sequence", OrderDirection::Desc)]);
        options.cursor.set(ArrayKey::from("$sequence"), Value::Int(40));
        options.cursor_direction = CursorDirection::Before;
        let sql = statement(Engine::MySql, true, vec![], options).await;
        assert_eq!(sql, deferred("`_id` > ? AND `table_main`._tenant IN (?)", "ASC"));
    }

    #[utopia_async::test]
    async fn reads_the_index_does_not_answer_read_their_rows_directly() {
        let direct = |sql: &str| !sql.contains("page_ids");
        let deep = || find(Some(25), Some(THRESHOLD), SEQUENCE_ASC);
        // A table of the tenant's own: its fast path reads the primary key in order.
        let sql = statement(Engine::MariaDb, false, vec![], deep()).await;
        assert_eq!(sql, "SELECT * FROM `db`.`ns_items` AS `table_main` ORDER BY `_id` ASC LIMIT 25 OFFSET 1000");
        // Filters, searches and selections.
        for query in [Query::greater_than("score", 1), Query::search("name", "n1"), Query::select(vec!["name"])] {
            let sql = statement(Engine::MariaDb, true, vec![query], deep()).await;
            assert!(direct(&sql), "{sql}");
        }
        // No limit: the page is every row after the offset.
        assert!(direct(&statement(Engine::MariaDb, true, vec![], find(None, Some(THRESHOLD), SEQUENCE_ASC)).await));
        // Orders the index does not hold.
        for order in [
            &[("$id", OrderDirection::Asc)][..],
            &[("score", OrderDirection::Desc), ("$sequence", OrderDirection::Asc)],
            &[("$sequence", OrderDirection::Random)],
        ] {
            let sql = statement(Engine::MariaDb, true, vec![], find(Some(25), Some(THRESHOLD), order)).await;
            assert!(direct(&sql), "{order:?}: {sql}");
        }
        // PostgreSQL and SQLite.
        for engine in [Engine::Postgres, Engine::Sqlite] {
            let sql = statement(engine, true, vec![], deep()).await;
            assert!(direct(&sql), "{engine:?}: {sql}");
        }
    }
}

mod parity {
    use super::*;

    /// How many documents each tenant holds.
    const DOCUMENTS: i64 = 2_600;

    async fn connect(engine: Engine) -> Option<Sql> {
        let port = if engine == Engine::MariaDb { 16306 } else { 16307 };
        match Sql::connect(engine, Config::mysql("localhost", port).user("root").password("password")).await {
            Ok(adapter) => Some(adapter),
            Err(e) => {
                eprintln!("skipping {engine:?}: {}", e.message());
                None
            }
        }
    }

    /// `DOCUMENTS` documents with seven scores, every third one readable by
    /// `user:x` and the others by `any`; under shared tables, as many of
    /// tenant 8 between them.
    async fn fixture(engine: Engine, shared: bool) -> Option<(Sql, Collection)> {
        let adapter = connect(engine).await?;
        let label = if engine == Engine::MariaDb { "mariadb" } else { "mysql" };
        let db = format!("deferred_page_{label}{}", if shared { "_shared" } else { "" });
        adapter.set_database(&db);
        adapter.set_namespace("ns");
        adapter.set_shared_tables(shared);
        if shared {
            adapter.set_tenant(Value::Int(7));
        }
        let _ = adapter.delete(&db).await;
        adapter.create(&db).await.unwrap();
        let authorization = Authorization::new(true);
        authorization.disable();
        adapter.set_authorization(Arc::new(authorization));
        adapter.add_write_hook(Arc::new(Permissions::new()));
        let collection = collection(true);
        adapter.create_collection("items", collection.attributes().unwrap(), &[]).await.unwrap();

        let tenants: &[i64] = if shared { &[7, 8] } else { &[7] };
        for chunk in (0..DOCUMENTS).collect::<Vec<_>>().chunks(200) {
            for &tenant in tenants {
                if shared {
                    adapter.set_tenant(Value::Int(tenant));
                }
                let documents = chunk
                    .iter()
                    .map(|&i| {
                        let mut array = Array::new();
                        array.set(ArrayKey::from("$id"), s(&format!("t{tenant}d{i:05}")));
                        let reader = if i % 3 == 0 { "read(\"user:x\")" } else { "read(\"any\")" };
                        array.set(ArrayKey::from("$permissions"), Value::Array(Array::from_list(vec![s(reader)])));
                        array.set(ArrayKey::from("$createdAt"), s("2024-01-02 03:04:05.678"));
                        array.set(ArrayKey::from("$updatedAt"), s("2024-01-02 03:04:05.678"));
                        array.set(ArrayKey::from("score"), Value::Int((i * 5) % 7));
                        array.set(ArrayKey::from("name"), s(&format!("n{}", i % 11)));
                        Document::new(array).unwrap()
                    })
                    .collect();
                adapter.create_documents(&collection, documents).await.unwrap();
            }
        }
        if shared {
            adapter.set_tenant(Value::Int(7));
        }
        Some((adapter, collection))
    }

    fn ids(documents: &[Document]) -> Vec<String> {
        documents.iter().map(|d| d.id().to_string()).collect()
    }

    /// Records each statement as it runs.
    struct Ran(Arc<Mutex<Vec<String>>>);

    impl Transform for Ran {
        fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
            self.0.lock().unwrap().push(query.clone());
            Ok(query)
        }
    }

    /// The adapter, its profiler and the statements it ran.
    type Fixture = (Sql, Arc<Profiler>, Arc<Mutex<Vec<String>>>);

    /// Checks pages at and past the threshold against a direct read of the
    /// rows from the start, sliced; that each page was deferred or not; and
    /// that the profiler recorded the direct statement PHP runs, without
    /// the deferral or the hints.
    async fn check(
        (adapter, profiler, ran): &Fixture,
        collection: &Collection,
        label: &str,
        queries: Vec<Query>,
        base: Find,
        defers: bool,
    ) {
        let limit = 25;
        for offset in [THRESHOLD, THRESHOLD + 333, 1_600, DOCUMENTS - 10, DOCUMENTS + 5] {
            let mut direct = base.clone();
            direct.limit = Some(offset + limit);
            direct.offset = Some(0);
            let all = adapter.find(collection, queries.clone(), direct).await.unwrap();
            let start = (offset as usize).min(all.len());
            let expected: Vec<&Document> = all[start..].iter().collect();

            let mut deferred = base.clone();
            deferred.limit = Some(limit);
            deferred.offset = Some(offset);
            profiler.reset();
            ran.lock().unwrap().clear();
            let page = adapter.find(collection, queries.clone(), deferred).await.unwrap();
            let statements = ran.lock().unwrap().clone();
            assert_eq!(statements.len(), 1, "{label} offset {offset}");
            assert_eq!(statements[0].contains("page_ids"), defers, "{label} offset {offset}");
            let logs = profiler.logs();
            assert_eq!(logs.len(), 1, "{label} offset {offset}");
            let logged = &logs[0].query;
            assert!(
                ["page_ids", "IGNORE INDEX", "/*+"].iter().all(|rewrite| !logged.contains(rewrite)),
                "{label} offset {offset}: {logged}"
            );
            // The fast path of a table of the tenant's own writes its page in.
            if !logged.ends_with(&format!("LIMIT {limit} OFFSET {offset}")) {
                assert!(logged.ends_with("LIMIT ? OFFSET ?"), "{label} offset {offset}: {logged}");
                let bindings: Vec<Value> = logs[0].bindings.values().cloned().collect();
                assert_eq!(
                    bindings[bindings.len() - 2..],
                    [Value::Int(limit), Value::Int(offset)],
                    "{label} offset {offset}"
                );
            }

            assert_eq!(page.len(), expected.len(), "{label} offset {offset}");
            for (got, want) in page.iter().zip(&expected) {
                assert_eq!(got.as_array(), want.as_array(), "{label} offset {offset}");
            }
            if offset < DOCUMENTS {
                assert!(!page.is_empty() || all.len() <= offset as usize, "{label} offset {offset}");
            }
        }
    }

    async fn scenario(engine: Engine, shared: bool) {
        let Some((adapter, collection)) = fixture(engine, shared).await else { return };
        let profiler = Arc::new(Profiler::new());
        profiler.enable();
        adapter.set_profiler(Some(profiler.clone()));
        let ran = Arc::new(Mutex::new(Vec::new()));
        adapter.add_transform("ran", Arc::new(Ran(ran.clone())));
        let fx = (adapter, profiler, ran);
        let adapter = &fx.0;

        let ascending = SEQUENCE_ASC;
        let descending = &[("$sequence", OrderDirection::Desc)];
        check(&fx, &collection, "ascending", vec![], find(None, None, ascending), shared).await;
        check(&fx, &collection, "descending", vec![], find(None, None, descending), shared).await;

        // Cursors, after and before, from the 100th document in each order.
        for order in [ascending, descending] {
            let first = adapter.find(&collection, vec![], find(Some(100), Some(0), order)).await.unwrap();
            let cursor = first.last().unwrap().as_array().clone();
            for direction in [CursorDirection::After, CursorDirection::Before] {
                let mut base = find(None, None, order);
                base.cursor = cursor.clone();
                base.cursor_direction = direction;
                check(&fx, &collection, &format!("cursor {direction:?} {order:?}"), vec![], base, shared).await;
            }
        }

        // The reads that stay direct give the same pages.
        let by_score = &[("score", OrderDirection::Desc), ("$sequence", OrderDirection::Asc)];
        check(&fx, &collection, "ties", vec![], find(None, None, by_score), false).await;
        let filters = vec![Query::greater_than("score", 1)];
        check(&fx, &collection, "filtered", filters, find(None, None, ascending), false).await;

        // Document permissions: only the documents `any` may read.
        let authorization = Authorization::new(true);
        authorization.add_role("any");
        adapter.set_authorization(Arc::new(authorization));
        check(&fx, &collection, "permissions", vec![], find(None, None, ascending), shared).await;
        let readable = adapter.find(&collection, vec![], find(Some(10_000), Some(0), ascending)).await.unwrap();
        assert_eq!(readable.len() as i64, DOCUMENTS - (DOCUMENTS + 2) / 3);
        assert!(ids(&readable).iter().all(|id| id.starts_with("t7")));
    }

    #[utopia_async::test]
    async fn mariadb() {
        scenario(Engine::MariaDb, false).await;
    }

    #[utopia_async::test]
    async fn mariadb_shared() {
        scenario(Engine::MariaDb, true).await;
    }

    #[cfg(feature = "mysql")]
    #[utopia_async::test]
    async fn mysql() {
        scenario(Engine::MySql, false).await;
    }

    #[cfg(feature = "mysql")]
    #[utopia_async::test]
    async fn mysql_shared() {
        scenario(Engine::MySql, true).await;
    }
}
