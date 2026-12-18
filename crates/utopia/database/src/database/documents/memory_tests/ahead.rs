//! A document read again from the database starts its independent decodes for the identity
//! it had when last read, together with its own read, and reads as when they run in their turn.
//! Decodes made for an identity the document no longer has are not used, and an error reaches
//! the caller as it would.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::s;
use crate::attribute::Attribute;
use crate::database::filters::{Filter, remove_global_filter};
use crate::database::testing::block_on;
use crate::database::testing_memory::{collection, crud, doc, memory};
use crate::database::{Database, Finally};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::value::Value;

/// Fills its attribute with the identity it was given, counting the decodes given a document
/// that holds nothing but an identity (a decode made ahead).
struct Identity {
    independent: bool,
    fails: Arc<AtomicBool>,
    ahead: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl Filter for Identity {
    async fn encode(
        &self,
        _: Value,
        _: &mut Document,
        _: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        Ok(Value::Null)
    }

    async fn decode(
        &self,
        _: Value,
        document: &Document,
        _: &Database,
        attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        if document.get("name").is_none() {
            self.ahead.fetch_add(1, Ordering::SeqCst);
        }
        if self.fails.load(Ordering::SeqCst) {
            return Err(Error::database(format!("{attribute} failed")));
        }
        let sequence = document.sequence().map(crate::value::to_text).unwrap_or_default();
        Ok(s(&format!("{attribute}:{}:{sequence}:{}", document.id(), document.collection())))
    }

    fn signature(&self) -> String {
        "identity:identity".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }

    fn independent(&self) -> bool {
        self.independent
    }
}

/// Registers an [`Identity`] filter as `name`: how many decodes it made ahead.
fn register(name: &str, independent: bool, fails: Arc<AtomicBool>) -> Arc<AtomicUsize> {
    let ahead = Arc::new(AtomicUsize::new(0));
    Database::add_filter(name, Arc::new(Identity { independent, fails, ahead: ahead.clone() }));
    ahead
}

fn filtered(key: &str, filter: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 64);
    attribute.filters = vec![filter.to_owned()];
    attribute
}

/// A database of its own (named `name`) with `projects`, whose `keys`, `webhooks` and `blocks`
/// are filtered by `filter`, and `p1` stored.
async fn projects(name: &str, filter: &str) -> Database {
    let db = memory(name).await;
    db.authorization().add_role("any");
    let attributes = vec![
        filtered("keys", filter),
        Attribute::string("name", 64),
        filtered("webhooks", filter),
        filtered("blocks", filter),
    ];
    collection(&db, "projects", attributes, crud(), false).await;
    db.create_document("projects", doc(vec![("$id", s("p1")), ("name", s("Ada"))])).await.unwrap();
    db
}

/// Unstamped text of a document read.
fn unstamped(mut document: Document) -> String {
    for stamp in ["$createdAt", "$updatedAt"] {
        document.put(stamp, Value::Null);
    }
    format!("{document:?}")
}

#[test]
fn a_read_again_decodes_ahead_and_reads_as_in_turn() {
    let _filters = crate::database::fixtures::global_filters();
    let ahead = register("identityAhead", true, Arc::default());
    let in_turn = register("identityInTurn", false, Arc::default());
    let _restore = Finally::new(|| {
        remove_global_filter("identityAhead");
        remove_global_filter("identityInTurn");
    });
    block_on(async {
        let db = projects("ahead-again", "identityAhead").await;
        let first = db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        assert_eq!(ahead.load(Ordering::SeqCst), 0, "nothing is remembered before the first read");
        let again = db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        assert_eq!(ahead.load(Ordering::SeqCst), 3, "the second read decodes each attribute ahead");
        assert_eq!(unstamped(again.clone()), unstamped(first));

        let plain = projects("ahead-plain", "identityInTurn").await;
        plain.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        let in_turn_read = plain.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        assert_eq!(in_turn.load(Ordering::SeqCst), 0, "a filter that is not independent waits for the document");
        assert_eq!(unstamped(again.clone()), unstamped(in_turn_read));
        assert_eq!(again.get("keys"), Some(&s("keys:p1:1:projects")));
        assert_eq!(again.get("blocks"), Some(&s("blocks:p1:1:projects")));
    });
}

#[test]
fn a_document_created_again_under_its_id_is_decoded_for_its_new_sequence() {
    let _filters = crate::database::fixtures::global_filters();
    let ahead = register("identityRecreated", true, Arc::default());
    let _restore = Finally::new(|| remove_global_filter("identityRecreated"));
    block_on(async {
        let db = projects("ahead-recreated", "identityRecreated").await;
        db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        db.delete_document("projects", "p1").await.unwrap();
        db.create_document("projects", doc(vec![("$id", s("p1")), ("name", s("Ada"))])).await.unwrap();
        let read = db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        assert_eq!(read.get("keys"), Some(&s("keys:p1:2:projects")));
        assert_eq!(read.get("webhooks"), Some(&s("webhooks:p1:2:projects")));
        assert_eq!(ahead.load(Ordering::SeqCst), 3, "the decodes made for the old sequence are dropped");
    });
}

#[test]
fn an_error_decoded_ahead_is_the_one_read_in_turn() {
    let _filters = crate::database::fixtures::global_filters();
    let fails = Arc::new(AtomicBool::new(false));
    let ahead = register("identityFailing", true, fails.clone());
    let _restore = Finally::new(|| remove_global_filter("identityFailing"));
    block_on(async {
        let db = projects("ahead-failing", "identityFailing").await;
        db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        fails.store(true, Ordering::SeqCst);
        let error = db.get_document("projects", "p1", Vec::new(), false).await.unwrap_err();
        assert_eq!(error.message(), "keys failed");
        assert_eq!(ahead.load(Ordering::SeqCst), 3);
    });
}

#[test]
fn a_document_gone_since_its_last_read_reads_as_missing() {
    let _filters = crate::database::fixtures::global_filters();
    let fails = Arc::new(AtomicBool::new(false));
    register("identityGone", true, fails.clone());
    let _restore = Finally::new(|| remove_global_filter("identityGone"));
    block_on(async {
        let db = projects("ahead-gone", "identityGone").await;
        db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        db.delete_document("projects", "p1").await.unwrap();
        fails.store(true, Ordering::SeqCst);
        let read = db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        assert!(read.is_empty(), "the decodes made ahead fail, and are not used: {read:?}");
    });
}

/// Reads, with authorization skipped, the documents of the collection named after the attribute
/// whose `projectInternalId` is the document's `$sequence`: a sub-query, as Appwrite's are.
struct Finds {
    independent: bool,
}

#[async_trait::async_trait]
impl Filter for Finds {
    async fn encode(
        &self,
        _: Value,
        _: &mut Document,
        _: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        Ok(Value::Null)
    }

    async fn decode(
        &self,
        _: Value,
        document: &Document,
        database: &Database,
        attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        let sequence = document.sequence().map(crate::value::to_text).unwrap_or_default();
        let queries = vec![crate::query::Query::equal("projectInternalId", [sequence.as_str()])];
        let found = database
            .authorization()
            .skip(database.find(attribute, queries, crate::permission::PermissionType::Read))
            .await?;
        Ok(crate::value::list(found.into_iter().map(Value::from)))
    }

    fn signature(&self) -> String {
        "finds:finds".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }

    fn independent(&self) -> bool {
        self.independent
    }
}

/// How long reads of `p1` take, first and again, when each read of a document or a list of
/// documents takes [`LATENCY`] and `p1`'s `keys`, `webhooks`, `platforms` and `blocks` are
/// found with a [`Finds`] filter named `filter`; and `p1` as read again.
async fn timed(name: &str, filter: &str) -> (std::time::Duration, std::time::Duration, Document) {
    let spy = crate::database::spy::Spy::memory();
    let db = crate::database::testing_memory::database_on(spy.clone(), name).await;
    db.authorization().add_role("any");
    let lists = ["keys", "webhooks", "platforms", "blocks"];
    let mut attributes = vec![Attribute::string("name", 64)];
    attributes.extend(lists.iter().map(|list| filtered(list, filter)));
    collection(&db, "projects", attributes, crud(), false).await;
    for list in lists {
        collection(&db, list, vec![Attribute::string("projectInternalId", 64)], crud(), false).await;
    }
    let project = db.create_document("projects", doc(vec![("$id", s("p1")), ("name", s("Ada"))])).await.unwrap();
    let sequence = project.sequence().map(crate::value::to_text).unwrap_or_default();
    for list in lists {
        let item = doc(vec![("$id", s(&format!("{list}-1"))), ("projectInternalId", s(&sequence))]);
        db.create_document(list, item).await.unwrap();
    }
    spy.delay(LATENCY);
    let started = std::time::Instant::now();
    db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    let first = started.elapsed();
    let started = std::time::Instant::now();
    let again = db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    (first, started.elapsed(), again)
}

/// What each sub-query of `project` found, by attribute, as ids.
fn found(project: &Document) -> Vec<(String, Vec<String>)> {
    ["keys", "webhooks", "platforms", "blocks"]
        .iter()
        .map(|list| {
            let ids = match project.get(list) {
                Some(Value::Array(items)) => items
                    .values()
                    .map(|item| match item {
                        Value::Ext(crate::value::Ext::Document(found)) => found.id().to_owned(),
                        other => format!("{other:?}"),
                    })
                    .collect(),
                other => vec![format!("{other:?}")],
            };
            ((*list).to_owned(), ids)
        })
        .collect()
}

/// What a read of a document or a list takes in [`timed`].
const LATENCY: std::time::Duration = std::time::Duration::from_millis(100);

#[test]
fn a_document_read_again_takes_one_round_trip_with_its_sub_queries() {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter("findsAhead", Arc::new(Finds { independent: true }));
    Database::add_filter("findsInTurn", Arc::new(Finds { independent: false }));
    let _restore = Finally::new(|| {
        remove_global_filter("findsAhead");
        remove_global_filter("findsInTurn");
    });
    block_on(async {
        let (first, again, ahead) = timed("ahead-timed", "findsAhead").await;
        let (in_turn_first, in_turn_again, in_turn) = timed("ahead-timed-in-turn", "findsInTurn").await;
        eprintln!(
            "one document and 4 sub-queries at {LATENCY:?} a read: one by one {in_turn_first:?} and \
             {in_turn_again:?}; together {first:?}; together with the document {again:?}"
        );
        // One by one: the document, then each sub-query.
        assert!(in_turn_first >= LATENCY * 5 && in_turn_again >= LATENCY * 5, "{in_turn_first:?} {in_turn_again:?}");
        // The first read: the document, then the sub-queries together.
        assert!(first >= LATENCY * 2 && first < LATENCY * 3, "{first:?}");
        // Read again: the sub-queries together with the document.
        assert!(again >= LATENCY && again < LATENCY * 2, "{again:?}");
        assert_eq!(found(&ahead), found(&in_turn));
        assert_eq!(found(&ahead)[0], ("keys".to_owned(), vec!["keys-1".to_owned()]));
    });
}
