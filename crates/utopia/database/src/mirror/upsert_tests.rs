//! Upserts through a mirror of two SQLite databases in memory, as PHP runs
//! them: the destination is given only what each document was given, under
//! the id and dates the source wrote it with, and the batches the source
//! committed before a later one failed.
//!
//! PHP: `tests/unit/MirrorTest.php` (the upsert additions of #1108).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::{Filter, Mirror};
use crate::adapter::sql::driver::Config;
use crate::adapter::sql::{Engine, Sql};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::Database;
use crate::database::testing::block_on;
use crate::database::testing_memory::{crud, database_on};
use crate::document::Document;
use crate::error::{Kind, Result};
use crate::value::Value;

const COLLECTION: &str = "posts";

/// `self::sqlite()`.
async fn sqlite() -> Database {
    database_on(Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.expect("SQLite")), "mirror").await
}

/// `seed()`: posts of a title and views, created through the mirror, holding
/// `first`.
async fn seed(mirror: &Mirror) {
    let posts = Collection::create(
        COLLECTION,
        "",
        vec![Attribute::string("title", 64), Attribute::integer("views")],
        vec![],
        Some(crud()),
        false,
        Default::default(),
    )
    .unwrap();
    mirror.create_collection(posts).await.unwrap();
    mirror.create_document(COLLECTION, post("first", "first", Some(1))).await.unwrap();
}

/// A mirror of two new SQLite databases, seeded, with `filters`
/// (`filtered()`).
async fn mirror(filters: Vec<Arc<dyn Filter>>) -> (Mirror, Database, Database) {
    let source = sqlite().await;
    let destination = sqlite().await;
    seed(&Mirror::new(source.clone(), Some(destination.clone()), Vec::new())).await;
    (Mirror::new(source.clone(), Some(destination.clone()), filters), source, destination)
}

fn post(id: &str, title: &str, views: Option<i64>) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id)).put("title", Value::from(title));
    if let Some(views) = views {
        document.put("views", Value::Int(views));
    }
    document
}

fn views(views: i64) -> Document {
    let mut document = Document::default();
    document.put("views", Value::Int(views));
    document
}

fn titled(title: &str) -> Document {
    let mut document = Document::default();
    document.put("title", Value::from(title));
    document
}

async fn stored(database: &Database, id: &str) -> Document {
    database.get_document(COLLECTION, id, Vec::new(), false).await.unwrap()
}

/// `mirroredUpserts()`.
#[derive(Clone, Copy, Debug)]
enum Upsert {
    Documents,
    Document,
}

impl Upsert {
    const ALL: [Upsert; 2] = [Upsert::Documents, Upsert::Document];

    async fn run(self, mirror: &Mirror, document: Document) -> Result<()> {
        match self {
            Upsert::Documents => mirror.upsert_documents(COLLECTION, vec![document], 100, None, None).await.map(drop),
            Upsert::Document => mirror.upsert_document(COLLECTION, document).await.map(drop),
        }
    }
}

/// Waits before each document reaches the destination, so a date the
/// destination stamps itself differs from the source's.
struct Delay;

#[async_trait]
impl Filter for Delay {
    async fn before_create_or_update_document(
        &self,
        _source: &Database,
        _destination: &Database,
        _collection_id: &str,
        document: Document,
    ) -> Result<Document> {
        std::thread::sleep(Duration::from_millis(5));
        Ok(document)
    }
}

/// PHP: `testAnUpsertReplaysOnlyWhatItWasGivenToTheDestination`.
#[test]
fn an_upsert_replays_only_what_it_was_given_to_the_destination() {
    for upsert in Upsert::ALL {
        block_on(async {
            let (mirror, _, destination) = mirror(Vec::new()).await;
            destination.update_document(COLLECTION, "first", views(5)).await.unwrap();

            upsert.run(&mirror, post("first", "renamed", None)).await.unwrap();

            let replica = stored(&destination, "first").await;
            assert_eq!(replica.get("title"), Some(&Value::from("renamed")), "{upsert:?}");
            assert_eq!(
                replica.get("views"),
                Some(&Value::Int(5)),
                "{upsert:?}: the destination keeps its own value of an attribute the upsert left out, not the source's"
            );
        });
    }
}

/// PHP: `testAnUpsertInsideATransactionReplaysTheDatesTheSourceWrote`.
#[test]
fn an_upsert_inside_a_transaction_replays_the_dates_the_source_wrote() {
    for upsert in Upsert::ALL {
        block_on(async {
            let (mirror, source, destination) = mirror(vec![Arc::new(Delay)]).await;

            mirror
                .with_transaction(|| {
                    let mirror = mirror.clone();
                    async move {
                        upsert.run(&mirror, post("first", "renamed", None)).await?;
                        upsert.run(&mirror, post("created", "created", None)).await
                    }
                })
                .await
                .unwrap();

            for id in ["first", "created"] {
                let written = stored(&source, id).await;
                let replica = stored(&destination, id).await;
                assert_eq!(written.get("title"), replica.get("title"), "{upsert:?}: {id}");
                assert_eq!(
                    written.created_at(),
                    replica.created_at(),
                    "{upsert:?}: the destination keeps the creation date the source wrote for {id}"
                );
                assert_eq!(
                    written.updated_at(),
                    replica.updated_at(),
                    "{upsert:?}: the destination keeps the update date the source wrote for {id}"
                );
            }
        });
    }
}

/// PHP: `testAnUpsertInsideATransactionReplaysTheIdTheSourceStores`.
#[test]
fn an_upsert_inside_a_transaction_replays_the_id_the_source_stores() {
    for upsert in Upsert::ALL {
        block_on(async {
            let (mirror, source, destination) = mirror(Vec::new()).await;
            source.create_document(COLLECTION, post("abc", "stored", Some(1))).await.unwrap();

            mirror
                .with_transaction(|| {
                    let mirror = mirror.clone();
                    async move { upsert.run(&mirror, post("ABC", "renamed", None)).await }
                })
                .await
                .unwrap();

            let replica = stored(&destination, "abc").await;
            assert_eq!(
                replica.id(),
                "abc",
                "{upsert:?}: the destination stores the document under the id the source stores"
            );
            assert_eq!(replica.get("title"), Some(&Value::from("renamed")), "{upsert:?}");
        });
    }
}

/// PHP: `testBatchesTheSourceCommittedBeforeALaterBatchFailedAreReplicated`.
#[test]
fn batches_the_source_committed_before_a_later_batch_failed_are_replicated() {
    block_on(async {
        let (mirror, source, destination) = mirror(Vec::new()).await;
        destination.update_document(COLLECTION, "first", titled("stale")).await.unwrap();

        let documents = vec![
            post("first", "first", None),
            post("created", "created", None),
            post("refused", &"x".repeat(65), None),
        ];
        let error = mirror.upsert_documents(COLLECTION, documents, 2, None, None).await.unwrap_err();
        assert_eq!(error.kind(), Kind::Structure, "A title longer than the attribute allows must be refused");

        assert_eq!(
            stored(&destination, "created").await.get("title"),
            Some(&Value::from("created")),
            "The committed batch reaches the destination"
        );
        assert_eq!(
            stored(&destination, "first").await.get("title"),
            Some(&Value::from("first")),
            "Its unchanged document repairs the destination"
        );
        assert!(stored(&destination, "refused").await.is_empty(), "The refused batch does not");
        assert!(stored(&source, "refused").await.is_empty());
    });
}

/// PHP: `testABatchTheSourceLeftUnchangedBeforeALaterBatchFailedRepairsTheDestination`.
#[test]
fn a_batch_the_source_left_unchanged_before_a_later_batch_failed_repairs_the_destination() {
    block_on(async {
        let (mirror, _, destination) = mirror(Vec::new()).await;
        destination.update_document(COLLECTION, "first", titled("stale")).await.unwrap();

        let documents = vec![post("first", "first", None), post("refused", &"x".repeat(65), None)];
        let error = mirror.upsert_documents(COLLECTION, documents, 1, None, None).await.unwrap_err();
        assert_eq!(error.kind(), Kind::Structure, "A title longer than the attribute allows must be refused");

        assert_eq!(
            stored(&destination, "first").await.get("title"),
            Some(&Value::from("first")),
            "The committed batch that changed nothing repairs the destination"
        );
        assert!(stored(&destination, "refused").await.is_empty(), "The refused batch does not reach it");
    });
}

/// Records the documents each upsert hands the destination.
#[derive(Default)]
struct Handed(std::sync::Mutex<Vec<Document>>);

#[async_trait]
impl Filter for Handed {
    async fn before_create_or_update_document(
        &self,
        _source: &Database,
        _destination: &Database,
        _collection_id: &str,
        document: Document,
    ) -> Result<Document> {
        self.0.lock().unwrap().push(document.clone());
        Ok(document)
    }
}

/// PHP: `upsertInBatches()` hands the mirror the very objects its batch then reads back into, so
/// the destination is handed each document as the source returns it, not as it was encoded for
/// the write.
#[test]
fn the_destination_is_handed_the_documents_as_the_source_reads_them_back() {
    block_on(async {
        let handed = Arc::new(Handed::default());
        let (mirror, source, _) = mirror(vec![handed.clone()]).await;

        mirror.upsert_documents(COLLECTION, vec![post("first", "renamed", None)], 100, None, None).await.unwrap();

        let written = stored(&source, "first").await;
        let handed = handed.0.lock().unwrap().clone();
        assert_eq!(handed.len(), 1);
        assert_eq!(handed[0].get("title"), Some(&Value::from("renamed")));
        assert_eq!(
            handed[0].updated_at(),
            written.updated_at(),
            "The destination is handed the update date as the source reads it back"
        );
    });
}
