//! A pool of Mongo connections converts documents without checking one out, so requests keep
//! working while every connection is out.
//!
//! Not in PHP, whose pool checks a connection out for each conversion and waits for it.

#![cfg(all(feature = "mongo", feature = "pool"))]

mod common;
#[allow(dead_code)]
mod mongo_probe;

use std::sync::Arc;

use common::doc;
use mongo_probe::{Fake, adapter};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::{Casting, Schemaless};
use utopia_database::value::Array;
use utopia_database::{Adapter, Attribute, Authorization, Collection, Database, Document};

/// How many requests write and read at once, on [`BURST_CONNECTIONS`] connections.
const BURST: usize = 60;
const BURST_CONNECTIONS: usize = 2;

type Connections = utopia_pools::Pool<Pooled, utopia_pools::Channel<Pooled>>;

const DATE: &str = "2026-01-02T03:04:05.678+00:00";

/// A pool of one Mongo connection that fails a checkout at once while it is out.
fn connections(mongo: Arc<dyn Adapter>) -> Connections {
    utopia_pools::Pool::new(
        utopia_pools::Channel::new(),
        "mongo",
        1,
        move || {
            let mongo = mongo.clone();
            async move { Ok::<_, utopia_database::Error>(Pooled(mongo)) }
        },
        0.0,
    )
    .unwrap()
}

fn events() -> Collection {
    let attributes = vec![Attribute::datetime("seen"), Attribute::integer("count")];
    Collection::create("events", "", attributes, vec![], None, true, Array::new()).unwrap()
}

fn event() -> Document {
    doc(&format!(r#"{{"$id": "one", "seen": "{DATE}", "count": 3, "undeclared": "{DATE}"}}"#))
}

/// What `casting` makes of an event on its way in and back, and of a date it is queried with.
fn casts(casting: &dyn Casting) -> (Document, Vec<Document>, utopia_database::Value) {
    let stored = casting.cast_before(&events(), event()).unwrap();
    let read = casting.cast_after(&events(), vec![stored.clone()]).unwrap();
    (stored, read, casting.cast_datetime(DATE).unwrap())
}

#[utopia_async::test]
async fn test_a_pool_casts_as_its_connections_do_while_every_connection_is_out() {
    for schemaless in [None, Some(false), Some(true)] {
        let mongo = Arc::new(adapter(Fake::new()).await);
        mongo.set_schemaless(schemaless.unwrap_or(false));
        let expected = casts(&*mongo);
        // The connection's own mode, which only a handle without one of its own follows.
        mongo.set_schemaless(schemaless.is_some_and(|mode| !mode));

        let connections = connections(mongo);
        Pool::new(connections.clone()).warm().await.unwrap();
        let handle = Pool::new(connections.clone());
        if let Some(mode) = schemaless {
            handle.set_schemaless(mode);
        }

        let out = connections.pop().await.unwrap();
        let answered = casts(handle.casting().expect("a pool of Mongo connections casts"));
        assert_eq!(format!("{answered:?}"), format!("{expected:?}"), "schemaless: {schemaless:?}");
        connections.reclaim(&out);
    }
}

/// Each request creates a document and reads it back over a handle of its own, as the API does.
/// Needs the MongoDB fixture, which CI's `database-crate` job always has.
#[test]
fn test_a_burst_creates_and_reads_while_every_connection_is_out() {
    if std::net::TcpStream::connect(("127.0.0.1", 16717)).is_err() {
        assert_ne!(std::env::var("GITHUB_JOB").as_deref(), Ok("database-crate"), "MongoDB fixture missing");
        eprintln!("skipping the MongoDB burst: nothing on localhost:16717");
        return;
    }
    let runtime = utopia_async::Builder::multi_thread().threads(4).build().unwrap();
    runtime.block_on(async {
        let schema = format!("mongo_burst_{}", std::process::id());
        let connections: Connections = {
            let schema = schema.clone();
            utopia_pools::Pool::new(
                utopia_pools::Channel::new(),
                "burst",
                BURST_CONNECTIONS,
                move || {
                    let config = utopia_mongo::Config::new(&schema, "localhost", 16717, "root", "password");
                    async move {
                        let client = utopia_mongo::Client::new(config).unwrap();
                        let mongo = utopia_database::adapter::mongo::Mongo::new(Arc::new(client)).await?;
                        Ok::<_, utopia_database::Error>(Pooled(Arc::new(mongo) as Arc<dyn Adapter>))
                    }
                },
                10.0,
            )
            .unwrap()
        };
        Pool::new(connections.clone()).warm().await.unwrap();
        let request = move || {
            let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
            let db = Database::new(Arc::new(Pool::new(connections.clone())), cache);
            db.set_authorization(Arc::new(Authorization::new(false)));
            db.set_database(&schema).set_namespace("burst");
            db
        };
        request().create(None).await.unwrap();
        request().create_collection(events()).await.unwrap();

        let requests: Vec<_> = (0..BURST)
            .map(|i| {
                let db = request();
                utopia_async::spawn(async move {
                    let id = format!("event{i}");
                    db.create_document("events", doc(&format!(r#"{{"$id": "{id}", "seen": "{DATE}", "count": {i}}}"#)))
                        .await?;
                    db.get_document("events", &id, Vec::new(), false).await
                })
            })
            .collect();
        let mut failed = Vec::new();
        for (i, request) in requests.into_iter().enumerate() {
            match request.await.unwrap() {
                Ok(read) => assert_eq!(read.get("count"), Some(&utopia_database::Value::from(i as i64))),
                Err(error) => failed.push(error.message().to_owned()),
            }
        }
        request().delete(None).await.unwrap();
        assert!(failed.is_empty(), "{} of {BURST} requests failed: {:?}", failed.len(), failed.first());
    });
}
