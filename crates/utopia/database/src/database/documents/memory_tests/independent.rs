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
    read_with(filter, stored, &[]).await
}

/// [`read`], with more attributes filtered by `filter`.
async fn read_with(filter: &str, stored: &AtomicBool, more: &[&str]) -> Result<Document> {
    read_bounded(filter, stored, more, crate::database::FAN_OUT, 0).await
}

/// [`read_with`] on a database whose fan-outs run `branches` beside their callers, `held` of
/// them taken by another fan-out while it reads.
async fn read_bounded(
    filter: &str,
    stored: &AtomicBool,
    more: &[&str],
    branches: usize,
    held: usize,
) -> Result<Document> {
    let db = memory("independent").await;
    db.set_fan_out(branches);
    let _held = db.fan_out(held);
    db.authorization().add_role("any");
    let mut attributes = vec![
        filtered("keys", &[filter]),
        filtered("tags", &["json"]),
        filtered("hooks", &[filter]),
        Attribute::string("name", 64),
        filtered("links", &[filter]),
    ];
    attributes.extend(more.iter().map(|key| filtered(key, &[filter])));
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

/// Unstamped text of a document read.
fn unstamped(mut document: Document) -> String {
    for stamp in ["$createdAt", "$updatedAt"] {
        document.put(stamp, Value::Null);
    }
    format!("{document:?}")
}

#[test]
fn more_independent_decodes_than_run_at_once_read_as_one_by_one() {
    let _filters = crate::database::fixtures::global_filters();
    let capped = register("readsCapped", true, Arc::default());
    let alone = register("readsCappedAlone", false, Arc::default());
    let _restore = Finally::new(|| {
        remove_global_filter("readsCapped");
        remove_global_filter("readsCappedAlone");
    });
    let more = ["webhooks", "platforms", "blocks", "sessions", "tokens", "challenges", "targets"];
    block_on(async {
        let concurrent = read_with("readsCapped", &AtomicBool::new(false), &more).await.unwrap();
        let sequential = read_with("readsCappedAlone", &AtomicBool::new(false), &more).await.unwrap();
        assert_eq!(capped.load(Ordering::SeqCst), 8);
        assert_eq!(alone.load(Ordering::SeqCst), 1);
        assert_eq!(unstamped(concurrent.clone()), unstamped(sequential));
        assert_eq!(concurrent.get("tokens"), Some(&s("tokens:m1:1:movies")));
    });
}

#[test]
fn independent_decodes_beside_the_caller_take_the_free_branches_only() {
    let _filters = crate::database::fixtures::global_filters();
    let bounded = register("readsBounded", true, Arc::default());
    let alone = register("readsBoundedAlone", false, Arc::default());
    let _restore = Finally::new(|| {
        remove_global_filter("readsBounded");
        remove_global_filter("readsBoundedAlone");
    });
    let more = ["webhooks", "platforms", "blocks", "sessions", "tokens", "challenges", "targets"];
    block_on(async {
        let sequential = read_with("readsBoundedAlone", &AtomicBool::new(false), &more).await.unwrap();
        for (branches, held, most) in [(2, 0, 3), (7, 5, 3), (7, 7, 1), (0, 0, 1)] {
            bounded.store(0, Ordering::SeqCst);
            let read = read_bounded("readsBounded", &AtomicBool::new(false), &more, branches, held).await.unwrap();
            assert_eq!(bounded.load(Ordering::SeqCst), most, "{branches} branches, {held} held");
            assert_eq!(
                unstamped(read).replace("readsBounded", ""),
                unstamped(sequential.clone()).replace("readsBoundedAlone", "")
            );
        }
        assert_eq!(alone.load(Ordering::SeqCst), 1);
    });
}

/// Holds the decode of `keys` until the decode of `last` starts, for at most a few seconds
/// (`released` is cleared for good when one waits that long); fills every attribute as
/// [`Reads`] does.
struct HeldBack {
    last: &'static str,
    started: utopia_async::sync::Notify,
    released: AtomicBool,
}

#[async_trait::async_trait]
impl Filter for HeldBack {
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
        if attribute == self.last {
            self.started.notify_one();
        }
        if attribute == "keys" {
            let started = utopia_async::timeout(std::time::Duration::from_secs(5), self.started.notified()).await;
            if started.is_err() {
                self.released.store(false, Ordering::SeqCst);
            }
        } else {
            utopia_async::yield_now().await;
        }
        let sequence = document.sequence().map(crate::value::to_text).unwrap_or_default();
        Ok(s(&format!("{attribute}:{}:{sequence}:{}", document.id(), document.collection())))
    }

    fn signature(&self) -> String {
        "held:held".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }

    fn independent(&self) -> bool {
        true
    }
}

/// With more independent decodes than run at once, one that is slow holds back no other: the
/// last starts once any earlier one ends, while the first still runs.
#[test]
fn a_slow_decode_holds_back_no_other() {
    let _filters = crate::database::fixtures::global_filters();
    let more = ["webhooks", "platforms", "blocks", "sessions", "tokens", "challenges", "targets"];
    let held = Arc::new(HeldBack {
        last: "targets",
        started: utopia_async::sync::Notify::new(),
        released: AtomicBool::new(true),
    });
    Database::add_filter("readsHeldBack", held.clone());
    let alone = register("readsHeldBackAlone", false, Arc::default());
    let _restore = Finally::new(|| {
        remove_global_filter("readsHeldBack");
        remove_global_filter("readsHeldBackAlone");
    });
    block_on(async {
        let concurrent = read_with("readsHeldBack", &AtomicBool::new(false), &more).await.unwrap();
        assert!(held.released.load(Ordering::SeqCst), "the last decode waited for the first to end");
        let sequential = read_with("readsHeldBackAlone", &AtomicBool::new(false), &more).await.unwrap();
        assert_eq!(alone.load(Ordering::SeqCst), 1);
        assert_eq!(unstamped(concurrent.clone()), unstamped(sequential));
        assert_eq!(concurrent.get("keys"), Some(&s("keys:m1:1:movies")));
        assert_eq!(concurrent.get("targets"), Some(&s("targets:m1:1:movies")));
    });
}
