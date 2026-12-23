//! The readback of a list of floats, which the SQL engines keep in a JSON column.
//!
//! MySQL parses the numbers of a JSON document itself and can return one a few units in the last
//! place off. That is no wrong write, so up to three units match there. MariaDB keeps the text it
//! was sent, and a single value has a column of its own: both stay exact.
//!
//! Needs MariaDB on localhost:16306 and MySQL on localhost:16307, and skips the one it cannot
//! reach, except in CI's `database-crate` job, where both are always up.
#![cfg(all(feature = "mariadb", feature = "mysql"))]

use std::sync::Arc;

use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::readback::{Label, Verdict, capture_create, capture_update};
use utopia_database::value::list;
use utopia_database::{Attribute, Authorization, Collection, Database, Document, Value};

/// The reading MySQL 8.0 returns as 225.09164428710935.
const SENT: f64 = 225.09164428710938;

async fn open(engine: Engine) -> Option<Database> {
    let port = if engine == Engine::MySql { 16307 } else { 16306 };
    let adapter = match Sql::connect(engine, Config::mysql("localhost", port).user("root").password("password")).await {
        Ok(adapter) => adapter,
        Err(error) => {
            assert_ne!(std::env::var("GITHUB_JOB").as_deref(), Ok("database-crate"), "{engine:?} fixture missing");
            eprintln!("skipping {engine:?}: {}", error.message());
            return None;
        }
    };
    let db = Database::new(Arc::new(adapter), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("readback_lists").set_namespace("ns");
    let _ = db.delete(None).await;
    db.create(None).await.unwrap();
    let attributes = vec![
        Attribute::double("readings").array(true),
        Attribute::double("single"),
        Attribute::integer("counts").array(true),
    ];
    db.create_collection(Collection::create("t", "t", attributes, vec![], None, false, Default::default()).unwrap())
        .await
        .unwrap();
    Some(db)
}

fn row(id: Option<&str>, single: f64) -> Document {
    let mut document = Document::default();
    if let Some(id) = id {
        document.put("$id", Value::from(id));
    }
    document.put("readings", list([Value::Float(SENT)])).put("single", Value::Float(single));
    document.put("counts", list([Value::Int(1_000_000_007)]));
    document
}

async fn edit(db: &Database, change: &str) {
    let sql = format!("UPDATE readback_lists.ns_t SET {change} WHERE _uid = 'd'");
    db.adapter().raw_query().unwrap().raw_mutation(&sql, Default::default()).await.unwrap();
}

/// How many units in the last place the stored list's number is off what was sent.
async fn units(db: &Database) -> u64 {
    let stored = db.get_document("t", "d", Vec::new(), false).await.unwrap();
    let Some(Value::Array(readings)) = stored.get("readings") else { panic!("no list") };
    let Some(Value::Float(reading)) = readings.values().next() else { panic!("no float") };
    reading.to_bits().abs_diff(SENT.to_bits())
}

async fn check(engine: Engine) {
    let Some(db) = open(engine).await else { return };
    let mysql = engine == Engine::MySql;

    // Test for SUCCESS: what the engine makes of the value matches, created and updated.
    let (created, snapshot) = capture_create("t", "d", db.create_document("t", row(Some("d"), 0.0))).await;
    created.unwrap();
    assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Match, "{engine:?}");
    let (updated, snapshot) = capture_update(db.update_document("t", "d", row(None, 1.0))).await;
    updated.unwrap();
    assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Match, "{engine:?}");
    // Test for FAILURE: the engine did move the number on MySQL, so an exact comparison refuses it.
    assert_eq!(units(&db).await, u64::from(mysql), "{engine:?}");

    // Both sides of the limit, as each engine returns them.
    let mut seen = Vec::new();
    for step in [-3_i64, 1, 2, 4, 5] {
        // The row before the update holds the number as the engine keeps it, not the last step's.
        db.update_document("t", "d", row(None, 0.5 + step as f64)).await.unwrap();
        let (updated, snapshot) = capture_update(db.update_document("t", "d", row(None, 1.0 + step as f64))).await;
        updated.unwrap();
        edit(&db, &format!("readings = '[{:?}]'", f64::from_bits(SENT.to_bits().wrapping_add_signed(step)))).await;
        let units = units(&db).await;
        let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
        let matches = units <= if mysql { 3 } else { 0 };
        assert_eq!(verdict, if matches { Verdict::Match } else { Verdict::Mismatch }, "{engine:?} {units} units");
        if let Some(detail) = detail {
            assert_eq!(detail.fields(), &[("attribute", "readings".into())]);
            let label = Label {
                key: "readings".into(),
                kind: "double",
                list: true,
                requested: Some(true),
                stored_is_old: Some(false),
            };
            assert_eq!(detail.labels(), &[label], "{engine:?}");
        }
        seen.push(units);
    }
    let edges = if mysql { [3, 4] } else { [1, 4] };
    assert!(edges.iter().all(|edge| seen.contains(edge)), "{engine:?} stored {seen:?}");

    // Test for FAILURE: a single value one unit off, which was not in the request, on either engine.
    let single = |units: u64| f64::from_bits(SENT.to_bits() + units);
    db.update_document("t", "d", row(None, single(0))).await.unwrap();
    let mut patch = Document::default();
    patch.put("readings", list([Value::Float(1.5)]));
    let (updated, snapshot) = capture_update(db.update_document("t", "d", patch)).await;
    updated.unwrap();
    edit(&db, &format!("single = {:?}", single(1))).await;
    let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
    assert_eq!(verdict, Verdict::Mismatch, "{engine:?}");
    let label =
        Label { key: "single".into(), kind: "double", list: false, requested: Some(false), stored_is_old: Some(false) };
    assert_eq!(detail.unwrap().labels(), &[label], "{engine:?}");

    // Test for FAILURE: a list of integers one off, on either engine.
    let (updated, snapshot) = capture_update(db.update_document("t", "d", row(None, 2.0))).await;
    updated.unwrap();
    edit(&db, "counts = '[1000000008]'").await;
    let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
    assert_eq!(verdict, Verdict::Mismatch, "{engine:?}");
    assert_eq!(detail.unwrap().fields(), &[("attribute", "counts".into())], "{engine:?}");
    db.delete(None).await.unwrap();
}

#[utopia_async::test]
async fn mysql_lists_match_within_three_units_in_the_last_place() {
    check(Engine::MySql).await;
}

#[utopia_async::test]
async fn mariadb_lists_match_exactly() {
    check(Engine::MariaDb).await;
}
