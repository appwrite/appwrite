//! A population of thousands of documents over two levels: authors, their
//! books (one-to-many) and tags (many-to-many), the books' reviews
//! (one-to-many) and publisher (many-to-one). Setting what a level read
//! grows with the documents read, not with their square: a list reading
//! many related documents must not hold its thread for seconds.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::*;
use crate::database::relationship_spy::Spy;

/// How many of each the fixture holds.
struct Sizes {
    authors: usize,
    books: usize,
    reviews: usize,
    tags: usize,
}

const DATE: &str = "2026-01-01T00:00:00.000+00:00";

fn dated(pairs: &[(&str, Value)]) -> Document {
    let mut document = doc(pairs);
    document.put("$createdAt", s(DATE));
    document.put("$updatedAt", s(DATE));
    document
}

async fn fixture(spy: &Arc<Spy>, sizes: &Sizes) -> Database {
    let db = database_on(spy.clone(), "large_population").await;
    db.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    db.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    db.set_preserve_dates(true);
    for id in ["authors", "books", "reviews", "tags", "publishers"] {
        collection(&db, id, vec![string("name", 64)], crud(), false).await;
    }
    for (collection, relationship) in [
        ("authors", Relationship::one_to_many("books").key("books").two_way(true).two_way_key("author")),
        ("authors", Relationship::many_to_many("tags").key("tags").two_way(true).two_way_key("authors")),
        ("books", Relationship::one_to_many("reviews").key("reviews").two_way(true).two_way_key("book")),
        ("books", Relationship::many_to_one("publishers").key("publisher")),
    ] {
        relate(&db, collection, relationship).await;
    }

    let named = |id: &str| dated(&[("$id", s(id)), ("name", s(id))]);
    let write = |collection: &'static str, documents: Vec<Document>| {
        let db = &db;
        async move {
            for batch in documents.chunks(BATCH_SIZE as usize) {
                db.create_documents(collection, batch.to_vec(), BATCH_SIZE, None).await.unwrap();
            }
        }
    };
    write("publishers", (0..10).map(|p| named(&format!("pu{p}"))).collect()).await;
    write("tags", (0..sizes.tags).map(|t| named(&format!("t{t}"))).collect()).await;
    let authors = (0..sizes.authors)
        .map(|a| {
            let tags: Vec<String> = (0..5).map(|i| format!("t{}", (a * 7 + i * 13) % sizes.tags)).collect();
            let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
            let mut author = named(&format!("a{a:05}"));
            author.put("tags", strs(&tags));
            author
        })
        .collect();
    write("authors", authors).await;
    let mut books = Vec::new();
    let mut reviews = Vec::new();
    for a in 0..sizes.authors {
        for b in 0..sizes.books {
            let id = format!("b{a:05}_{b:02}");
            let mut book = named(&id);
            book.put("author", s(&format!("a{a:05}")));
            book.put("publisher", s(&format!("pu{}", (a + b) % 10)));
            for r in 0..sizes.reviews {
                let mut review = named(&format!("r{a:05}_{b:02}_{r}"));
                review.put("book", s(&id));
                reviews.push(review);
            }
            books.push(book);
        }
    }
    write("books", books).await;
    write("reviews", reviews).await;
    db
}

fn sized(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Lists `limit` authors with every relationship populated on the pooled
/// path; how long it took, the longest a task ready beside it waited for
/// the thread, and a digest of what it read.
async fn list(db: &Database, spy: &Arc<Spy>, limit: usize) -> (Duration, Duration, u64, usize) {
    spy.read_concurrency.store(2, Ordering::SeqCst);
    // A tiny request on the same thread: a timer due every millisecond.
    let longest = Arc::new(std::sync::Mutex::new(Duration::ZERO));
    let probe = {
        let longest = longest.clone();
        utopia_async::spawn(async move {
            loop {
                let due = Instant::now() + Duration::from_millis(1);
                utopia_async::sleep(Duration::from_millis(1)).await;
                let late = Instant::now().saturating_duration_since(due);
                let mut longest = longest.lock().unwrap();
                *longest = (*longest).max(late);
            }
        })
    };
    utopia_async::sleep(Duration::from_millis(5)).await;
    let started = Instant::now();
    let found = db
        .find("authors", vec![Query::order_asc("$id", None), Query::limit(limit as i64)], PermissionType::Read)
        .await
        .unwrap();
    let elapsed = started.elapsed();
    utopia_async::sleep(Duration::from_millis(5)).await;
    probe.abort();
    let stalled = *longest.lock().unwrap();
    let shape = format!("{found:?}");
    (elapsed, stalled, xxhash_rust::xxh3::xxh3_64(shape.as_bytes()), shape.len())
}

// Not in PHP: scale. With the sizes from the environment it measures a
// large list (`--ignored --nocapture`).
#[utopia_async::test]
#[ignore = "measures a large population; run with --ignored --nocapture"]
async fn a_large_population_sets_its_documents_in_linear_time() {
    {
        let sizes = Sizes {
            authors: sized("POPULATION_AUTHORS", 2000),
            books: sized("POPULATION_BOOKS", 10),
            reviews: sized("POPULATION_REVIEWS", 3),
            tags: sized("POPULATION_TAGS", 200),
        };
        let spy = Spy::memory();
        let db = fixture(&spy, &sizes).await;
        for limit in [100, 1000, sizes.authors] {
            let (elapsed, stalled, digest, bytes) = list(&db, &spy, limit).await;
            eprintln!(
                "limit {limit:>5}: {elapsed:>10.1?}  longest stall {stalled:>10.1?}  digest {digest:016x}  {bytes} bytes"
            );
        }
    }
}
