//! A document's decodes by independent filters run at the same time, and the
//! document reads as when each runs in its attribute's turn.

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

/// Fills its attribute with what it read of the document, after yielding,
/// and counts how many of its decodes run at once.
struct Reads {
    independent: bool,
    fails: Arc<AtomicBool>,
    running: Arc<AtomicUsize>,
    most: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl Filter for Reads {
    async fn encode(&self, _: Value, _: &Document, _: &Database) -> Result<Value> {
        Ok(Value::Null)
    }

    async fn decode(&self, _: Value, document: &Document, _: &Database, attribute: &str) -> Result<Value> {
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        for _ in 0..3 {
            utopia_async::yield_now().await;
        }
        self.running.fetch_sub(1, Ordering::SeqCst);
        if self.fails.load(Ordering::SeqCst) {
            return Err(Error::database(format!("{attribute} failed")));
        }
        let sequence = document.sequence().map(crate::value::to_text).unwrap_or_default();
        Ok(s(&format!("{attribute}:{}:{sequence}:{}", document.id(), document.collection())))
    }

    fn signature(&self) -> String {
        "reads:reads".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }

    fn independent(&self) -> bool {
        self.independent
    }
}

/// Registers a [`Reads`] filter as `name`, failing once `fails` is set; the
/// most of its decodes that ran at once.
fn register(name: &str, independent: bool, fails: Arc<AtomicBool>) -> Arc<AtomicUsize> {
    let most = Arc::new(AtomicUsize::new(0));
    let filter = Reads { independent, fails, running: Arc::new(AtomicUsize::new(0)), most: most.clone() };
    Database::add_filter(name, Arc::new(filter));
    most
}

fn filtered(key: &str, filters: &[&str]) -> Attribute {
    let mut attribute = Attribute::string(key, 64);
    attribute.filters = filters.iter().map(|f| (*f).to_owned()).collect();
    attribute
}

/// `movies` with `keys`, `tags` (JSON), `hooks` and `links` filtered by
/// `filter`, and `m1` stored: `m1` as read once `stored` is set.
async fn read(filter: &str, stored: &AtomicBool) -> Result<Document> {
    let db = memory("independent").await;
    db.authorization().add_role("any");
    let attributes = vec![
        filtered("keys", &[filter]),
        filtered("tags", &["json"]),
        filtered("hooks", &[filter]),
        Attribute::string("name", 64),
        filtered("links", &[filter]),
    ];
    collection(&db, "movies", attributes, crud(), false).await;
    let movie = doc(vec![("$id", s("m1")), ("name", s("Alien")), ("tags", crate::value::list([s("space")]))]);
    db.create_document("movies", movie).await.unwrap();
    stored.store(true, Ordering::SeqCst);
    db.get_document("movies", "m1", Vec::new(), false).await
}

#[test]
fn independent_decodes_run_together_and_read_as_one_by_one() {
    let _filters = crate::database::fixtures::global_filters();
    let together = register("readsTogether", true, Arc::default());
    let alone = register("readsAlone", false, Arc::default());
    let _restore = Finally::new(|| {
        remove_global_filter("readsTogether");
        remove_global_filter("readsAlone");
    });
    block_on(async {
        let concurrent = read("readsTogether", &AtomicBool::new(false)).await.unwrap();
        let sequential = read("readsAlone", &AtomicBool::new(false)).await.unwrap();
        assert_eq!(together.load(Ordering::SeqCst), 3);
        assert_eq!(alone.load(Ordering::SeqCst), 1);
        let unstamped = |mut d: Document| {
            for stamp in ["$createdAt", "$updatedAt"] {
                d.put(stamp, Value::Null);
            }
            format!("{d:?}")
        };
        assert_eq!(unstamped(concurrent.clone()), unstamped(sequential));
        assert_eq!(concurrent.get("keys"), Some(&s("keys:m1:1:movies")));
        assert_eq!(concurrent.get("links"), Some(&s("links:m1:1:movies")));
    });
}

#[test]
fn the_first_attribute_that_fails_decides_the_error() {
    let _filters = crate::database::fixtures::global_filters();
    let fails = Arc::new(AtomicBool::new(false));
    register("readsFailing", true, fails.clone());
    let _restore = Finally::new(|| remove_global_filter("readsFailing"));
    block_on(async {
        let error = read("readsFailing", &fails).await.unwrap_err();
        assert_eq!(error.message(), "keys failed");
    });
}
