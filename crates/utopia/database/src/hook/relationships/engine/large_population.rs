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

/// The Memory adapter, or MariaDB on `localhost:$POPULATION_MARIADB_PORT` (root, `password`).
async fn adapter() -> Arc<Spy> {
    #[cfg(feature = "mariadb")]
    if let Some(port) = std::env::var("POPULATION_MARIADB_PORT").ok().and_then(|p| p.parse().ok()) {
        use crate::adapter::sql::{Engine, Sql, driver::Config};
        let config = Config::mysql("localhost", port).user("root").password("password");
        return Spy::new(Arc::new(Sql::connect(Engine::MariaDb, config).await.unwrap()));
    }
    Spy::memory()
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
#[ignore = "manual benchmark of the wall-clock time at full size; run with --ignored --nocapture"]
async fn a_large_population_sets_its_documents_in_linear_time() {
    {
        let sizes = Sizes {
            authors: sized("POPULATION_AUTHORS", 2000),
            books: sized("POPULATION_BOOKS", 10),
            reviews: sized("POPULATION_REVIEWS", 3),
            tags: sized("POPULATION_TAGS", 200),
        };
        let spy = adapter().await;
        let db = fixture(&spy, &sizes).await;
        for limit in [100, 1000, sizes.authors] {
            let (elapsed, stalled, digest, bytes) = list(&db, &spy, limit).await;
            eprintln!(
                "limit {limit:>5}: {elapsed:>10.1?}  longest stall {stalled:>10.1?}  digest {digest:016x}  {bytes} bytes"
            );
        }
    }
}

/// A list filtered on a related attribute that thousands of related
/// documents match (`equal("rate.currency", ["EUR"])`): the filter
/// becomes `equal("rate", [every matching id])` on the list's own read.
async fn filtered_fixture(spy: &Arc<Spy>, rates: usize) -> Database {
    let db = database_on(spy.clone(), "large_filter").await;
    db.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    db.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    db.set_preserve_dates(true);
    collection(&db, "rates", vec![string("currency", 8)], crud(), false).await;
    collection(&db, "payments", vec![string("kind", 16)], crud(), false).await;
    relate(&db, "payments", Relationship::many_to_one("rates").key("rate")).await;
    let rates: Vec<Document> = (0..rates)
        .map(|e| dated(&[("$id", s(&format!("r{e:07}"))), ("currency", s(if e % 10 == 9 { "GBP" } else { "EUR" }))]))
        .collect();
    for batch in rates.chunks(BATCH_SIZE as usize) {
        db.create_documents("rates", batch.to_vec(), BATCH_SIZE, None).await.unwrap();
    }
    let payments: Vec<Document> = (0..1000)
        .map(|t| {
            dated(&[
                ("$id", s(&format!("p{t:05}"))),
                ("kind", s("card")),
                ("rate", s(&format!("r{:07}", t * 7 % rates.len()))),
            ])
        })
        .collect();
    for batch in payments.chunks(BATCH_SIZE as usize) {
        db.create_documents("payments", batch.to_vec(), BATCH_SIZE, None).await.unwrap();
    }
    db
}

// Not in PHP: scale (`--ignored --nocapture`, `POPULATION_RATES`).
#[utopia_async::test]
#[ignore = "manual benchmark of the wall-clock time at full size; run with --ignored --nocapture"]
async fn a_relationship_filter_matching_many_documents_does_not_hold_the_thread() {
    let spy = adapter().await;
    let db = filtered_fixture(&spy, sized("POPULATION_RATES", 100_000)).await;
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
    for _ in 0..2 {
        utopia_async::sleep(Duration::from_millis(5)).await;
        *longest.lock().unwrap() = Duration::ZERO;
        let started = Instant::now();
        let find = db.find(
            "payments",
            vec![
                Query::select(["kind", "rate.*"]),
                Query::equal("kind", ["card"]),
                Query::equal("rate.currency", ["EUR"]),
                Query::order_desc("$createdAt", None),
                Query::limit(200),
            ],
            PermissionType::Read,
        );
        // As the API runs its requests.
        let find = crate::cooperative::cooperative(find);
        #[cfg(feature = "pool")]
        let timings = Arc::new(utopia_pools::Timings::default());
        #[cfg(feature = "pool")]
        let find = timings.clone().scope(find);
        let found = find.await.unwrap();
        let elapsed = started.elapsed();
        #[cfg(feature = "pool")]
        for phase in timings.phases() {
            eprintln!(
                "  {:<22} count {:>3}  total {:>10.1?}  longest {:>10.1?}",
                phase.phase(),
                phase.count(),
                phase.took(),
                phase.longest()
            );
        }
        utopia_async::sleep(Duration::from_millis(5)).await;
        let stalled = *longest.lock().unwrap();
        let digest = xxhash_rust::xxh3::xxh3_64(format!("{found:?}").as_bytes());
        eprintln!("{} found: {elapsed:>10.1?}  longest stall {stalled:>10.1?}  digest {digest:016x}", found.len());
    }
    probe.abort();
}

/// A list filtered on an attribute of the children of a one-to-many relationship, read from the
/// parent (`equal("transactions.currency", ["EUR"])` on `wallets`): the children that match are
/// read in full to collect their parents' ids.
async fn parent_fixture(spy: &Arc<Spy>, children: usize) -> Database {
    let db = database_on(spy.clone(), "large_parent_filter").await;
    db.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    db.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    db.set_preserve_dates(true);
    collection(&db, "wallets", vec![string("name", 32)], crud(), false).await;
    let mut attributes = vec![string("currency", 8), Attribute::integer("amount"), Attribute::float("rate")];
    for i in 0..8 {
        attributes.push(string(&format!("note{i}"), 64));
    }
    attributes.push(Attribute::datetime("bookedAt"));
    attributes.push(Attribute::boolean("settled"));
    collection(&db, "transactions", attributes, crud(), false).await;
    relate(
        &db,
        "wallets",
        Relationship::one_to_many("transactions").key("transactions").two_way(true).two_way_key("wallet"),
    )
    .await;
    let wallets: Vec<Document> =
        (0..1000).map(|w| dated(&[("$id", s(&format!("w{w:05}"))), ("name", s("wallet"))])).collect();
    for batch in wallets.chunks(BATCH_SIZE as usize) {
        db.create_documents("wallets", batch.to_vec(), BATCH_SIZE, None).await.unwrap();
    }
    let transactions: Vec<Document> = (0..children)
        .map(|t| {
            let mut d = dated(&[
                ("$id", s(&format!("t{t:07}"))),
                ("currency", s(if t % 10 == 9 { "GBP" } else { "EUR" })),
                ("amount", Value::Int(t as i64)),
                ("rate", Value::Float(1.25)),
                ("bookedAt", s(DATE)),
                ("settled", Value::Bool(t % 2 == 0)),
                ("wallet", s(&format!("w{:05}", t % 1000))),
            ]);
            for i in 0..8 {
                d.put(format!("note{i}"), s(&format!("note {i} of transaction {t} with some text")));
            }
            d
        })
        .collect();
    for batch in transactions.chunks(BATCH_SIZE as usize) {
        db.create_documents("transactions", batch.to_vec(), BATCH_SIZE, None).await.unwrap();
    }
    db
}

// Not in PHP: scale (`--ignored --nocapture`, `POPULATION_CHILDREN`).
#[utopia_async::test]
#[ignore = "manual benchmark of the wall-clock time at full size; run with --ignored --nocapture"]
async fn a_parent_side_relationship_filter_matching_many_children() {
    let spy = adapter().await;
    let db = parent_fixture(&spy, sized("POPULATION_CHILDREN", 100_000)).await;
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
    for _ in 0..sized("POPULATION_ROUNDS", 3) {
        utopia_async::sleep(Duration::from_millis(5)).await;
        *longest.lock().unwrap() = Duration::ZERO;
        let started = Instant::now();
        let find = db.find(
            "wallets",
            vec![
                Query::select(["name"]),
                Query::equal("transactions.currency", ["EUR"]),
                Query::order_desc("$createdAt", None),
                Query::limit(25),
            ],
            PermissionType::Read,
        );
        let find = crate::cooperative::cooperative(find);
        #[cfg(feature = "pool")]
        let timings = Arc::new(utopia_pools::Timings::default());
        #[cfg(feature = "pool")]
        let find = timings.clone().scope(find);
        let found = find.await.unwrap();
        let elapsed = started.elapsed();
        #[cfg(feature = "pool")]
        for phase in timings.phases() {
            eprintln!(
                "  {:<22} count {:>3}  total {:>10.1?}  longest {:>10.1?}",
                phase.phase(),
                phase.count(),
                phase.took(),
                phase.longest()
            );
        }
        utopia_async::sleep(Duration::from_millis(5)).await;
        let stalled = *longest.lock().unwrap();
        let digest = xxhash_rust::xxh3::xxh3_64(format!("{found:?}").as_bytes());
        eprintln!("{} found: {elapsed:>10.1?}  longest stall {stalled:>10.1?}  digest {digest:016x}", found.len());
    }
    probe.abort();
}

/// A read may select a relationship attribute's stored column only inside
/// `selecting_relationship_columns`, as the relationship filter reads the children's
/// back-references: a query's own select of it is still refused.
#[utopia_async::test]
async fn only_the_hook_s_own_reads_select_a_relationship_column() {
    let spy = Spy::memory();
    let db = parent_fixture(&spy, 30).await;
    let queries = || vec![Query::select(["$id", "wallet"]), Query::limit(i64::MAX)];
    let refused = db.skip_relationships(db.find("transactions", queries(), PermissionType::Read)).await;
    assert_eq!(refused.unwrap_err().message(), "Cannot select attributes: wallet");
    let read = db.skip_relationships(db.find("transactions", queries(), PermissionType::Read));
    let children = db.selecting_relationship_columns(read).await.unwrap();
    assert_eq!(children.len(), 30);
    for (t, child) in children.iter().enumerate() {
        assert_eq!(child.id(), format!("t{t:07}"));
        assert_eq!(child.get("wallet"), Some(&s(&format!("w{:05}", t % 1000))));
        assert!(child.get("currency").is_none());
    }
    let found = db
        .find(
            "wallets",
            vec![Query::select(["name"]), Query::equal("transactions.currency", ["GBP"]), Query::limit(100)],
            PermissionType::Read,
        )
        .await
        .unwrap();
    let ids: Vec<&str> = found.iter().map(|w| w.id()).collect();
    assert_eq!(ids, ["w00009", "w00019", "w00029"]);
}

/// The steps (`crate::macros::step!`) and the Spy's reads `find` takes.
async fn work(
    spy: &Arc<Spy>,
    find: impl std::future::Future<Output = crate::error::Result<Vec<Document>>>,
) -> (u64, usize) {
    let reads = || spy.finds.load(Ordering::SeqCst) + spy.document_reads.load(Ordering::SeqCst);
    crate::macros::steps();
    let before = reads();
    find.await.unwrap();
    (crate::macros::steps(), reads() - before)
}

/// At twice the size, at most about twice the steps and the reads.
fn grows_linearly(small: (u64, usize), large: (u64, usize)) {
    eprintln!("steps {} -> {}, reads {} -> {}", small.0, large.0, small.1, large.1);
    assert!(small.0 > 0, "no steps counted");
    assert!(large.0 * 10 <= small.0 * 22, "steps grew from {} to {} at twice the size", small.0, large.0);
    assert!(large.1 * 10 <= small.1 * 22, "reads grew from {} to {} at twice the size", small.1, large.1);
}

#[utopia_async::test]
async fn a_populated_list_grows_linearly() {
    let mut measured = Vec::new();
    for authors in [100, 200] {
        let spy = Spy::memory();
        let db = fixture(&spy, &Sizes { authors, books: 3, reviews: 2, tags: authors / 4 }).await;
        spy.read_concurrency.store(2, Ordering::SeqCst);
        let queries = vec![Query::order_asc("$id", None), Query::limit(authors as i64)];
        measured.push(work(&spy, db.find("authors", queries, PermissionType::Read)).await);
    }
    grows_linearly(measured[0], measured[1]);
}

#[utopia_async::test]
async fn a_relationship_filter_grows_linearly() {
    let mut measured = Vec::new();
    for rates in [150, 300] {
        let spy = Spy::memory();
        let db = filtered_fixture(&spy, rates).await;
        let queries = vec![
            Query::select(["kind", "rate.*"]),
            Query::equal("kind", ["card"]),
            Query::equal("rate.currency", ["EUR"]),
            Query::order_desc("$createdAt", None),
            Query::limit(200),
        ];
        measured.push(work(&spy, db.find("payments", queries, PermissionType::Read)).await);
    }
    grows_linearly(measured[0], measured[1]);
}

#[utopia_async::test]
async fn a_parent_side_relationship_filter_grows_linearly() {
    let mut measured = Vec::new();
    for children in [150, 300] {
        let spy = Spy::memory();
        let db = parent_fixture(&spy, children).await;
        let queries = vec![
            Query::select(["name"]),
            Query::equal("transactions.currency", ["EUR"]),
            Query::order_desc("$createdAt", None),
            Query::limit(25),
        ];
        measured.push(work(&spy, db.find("wallets", queries, PermissionType::Read)).await);
    }
    grows_linearly(measured[0], measured[1]);
}
