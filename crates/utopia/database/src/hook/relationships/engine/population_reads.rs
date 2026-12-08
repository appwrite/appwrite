//! A population reads the relationships of one level at the same time on a
//! pooled adapter, and sets them as PHP's `populateDocuments()` does, one
//! relationship after the other: the documents read alike either way, with
//! the same finds.
//!
//! The fixture is a collection with every relationship type on both of its
//! sides, as PHP's `RelationshipTests::testZoo` and the `*Tests.php` of
//! each type populate them: one-to-one, one-to-many and many-to-one both
//! one-way and two-way, many-to-many through its junction, and a second
//! level under the related documents.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::*;
use crate::database::relationship_spy::Spy;

/// How long each find on a collection takes: a round trip to a server.
const ROUND_TRIP: usize = 2;

/// `authors` with eight relationships, and `books` with three of its own.
async fn library(spy: &Arc<Spy>) -> Database {
    let db = database_on(spy.clone(), "population_reads").await;
    db.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    db.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    for id in ["authors", "profiles", "books", "tags", "publishers", "editors", "awards", "agents"] {
        collection(&db, id, vec![string("name", 64)], crud(), false).await;
    }
    // Reviews are read by their own permissions: the reader may not read `r2`.
    let any = Role::any();
    let reviews = vec![Permission::create(&any), Permission::update(&any), Permission::delete(&any)];
    collection(&db, "reviews", vec![string("name", 64)], reviews, true).await;
    let relationships = [
        ("authors", Relationship::one_to_one("profiles").key("profile")),
        ("authors", Relationship::one_to_one("agents").key("agent").two_way(true).two_way_key("client")),
        ("authors", Relationship::one_to_many("books").key("books").two_way(true).two_way_key("author")),
        ("authors", Relationship::one_to_many("awards").key("awards")),
        ("authors", Relationship::many_to_one("publishers").key("publisher")),
        ("authors", Relationship::many_to_one("editors").key("editor").two_way(true).two_way_key("authors")),
        ("authors", Relationship::many_to_many("tags").key("tags").two_way(true).two_way_key("authors")),
        ("books", Relationship::one_to_many("reviews").key("reviews").two_way(true).two_way_key("book")),
        ("books", Relationship::many_to_one("publishers").key("publisher")),
        ("books", Relationship::many_to_many("tags").key("tags").two_way_key("books")),
    ];
    for (collection, relationship) in relationships {
        relate(&db, collection, relationship).await;
    }

    let named = |id: &str| doc(&[("$id", s(id)), ("name", s(id))]);
    for (collection, ids) in [
        ("profiles", &["pr1", "pr2"][..]),
        ("agents", &["ag1"][..]),
        ("publishers", &["pu1", "pu2"][..]),
        ("editors", &["ed1"][..]),
        ("awards", &["aw1", "aw2", "aw3"][..]),
        ("tags", &["t1", "t2", "t3"][..]),
    ] {
        for id in ids {
            create(&db, collection, named(id)).await;
        }
    }
    let author = |id: &str, profile: &str, awards: &[&str], tags: &[&str]| {
        doc(&[
            ("$id", s(id)),
            ("name", s(id)),
            ("profile", s(profile)),
            ("publisher", s("pu1")),
            ("editor", s("ed1")),
            ("awards", strs(awards)),
            ("tags", strs(tags)),
        ])
    };
    let mut a1 = author("a1", "pr1", &["aw1", "aw2"], &["t3", "t1"]);
    a1.put("agent", s("ag1"));
    create(&db, "authors", a1).await;
    create(&db, "authors", author("a2", "pr2", &["aw3"], &["t2"])).await;
    for (id, author, publisher, tags) in
        [("b1", "a1", "pu2", &["t1", "t2"][..]), ("b2", "a1", "pu1", &["t2"][..]), ("b3", "a2", "pu2", &[][..])]
    {
        let book = doc(&[
            ("$id", s(id)),
            ("name", s(id)),
            ("author", s(author)),
            ("publisher", s(publisher)),
            ("tags", strs(tags)),
        ]);
        create(&db, "books", book).await;
    }
    for (id, book, reader) in
        [("r1", "b1", Role::any()), ("r2", "b1", Role::user("nobody", "")), ("r3", "b2", Role::any())]
    {
        let permissions = perms(&[Permission::read(&reader), Permission::update(&any), Permission::delete(&any)]);
        let review = doc(&[("$id", s(id)), ("name", s(id)), ("book", s(book)), ("$permissions", permissions)]);
        create(&db, "reviews", review).await;
    }
    db
}

/// What a read returned, keys and their order included, without the
/// timestamps that differ between two reads.
fn shape(documents: &[Document]) -> String {
    format!("{documents:?}")
}

/// The authors as a getDocument and a find read them, the finds on
/// collections they took, the most that ran at once, and how long they
/// took, with the spy telling the population `concurrency` reads may run.
async fn read(db: &Database, spy: &Arc<Spy>, concurrency: usize) -> (String, usize, usize, Duration) {
    spy.read_concurrency.store(concurrency, Ordering::SeqCst);
    spy.find_millis.store(ROUND_TRIP, Ordering::SeqCst);
    spy.reset();
    let started = Instant::now();
    let author = db.get_document("authors", "a1", Vec::new(), false).await.unwrap();
    let elapsed = started.elapsed();
    let authors = db.find("authors", vec![Query::order_asc("$id", None)], PermissionType::Read).await.unwrap();
    let finds = spy.finds.load(Ordering::SeqCst);
    let most = spy.most_finding.load(Ordering::SeqCst);
    spy.find_millis.store(0, Ordering::SeqCst);
    (shape(&[vec![author], authors].concat()), finds, most, elapsed)
}

// PHP: RelationshipTests::testZoo and the `*Tests.php` of each type populate every relationship of a level, which
// here run at the same time: the documents and the finds are those of reading them one by one.
#[test]
fn a_levels_relationships_read_together_and_populate_as_one_by_one() {
    block_on(async {
        let spy = Spy::memory();
        let db = library(&spy).await;

        let (alone, alone_finds, alone_most, _) = read(&db, &spy, 1).await;
        let (together, together_finds, together_most, _) = read(&db, &spy, 8).await;

        assert_eq!(together, alone);
        assert_eq!(together_finds, alone_finds);
        assert_eq!(alone_most, 1);
        assert_eq!(together_most, Relationships::RELATIONSHIPS_AT_ONCE);

        let author = db.get_document("authors", "a1", Vec::new(), false).await.unwrap();
        let books = author.get("books").unwrap();
        let Value::Array(books) = books else { panic!("books are a list") };
        let ids: Vec<String> = books
            .values()
            .map(|book| match book {
                Value::Ext(value::Ext::Document(book)) => book.id().to_owned(),
                _ => panic!("a book is a document"),
            })
            .collect();
        assert_eq!(ids, ["b1", "b2"]);
        let tags: Vec<String> = match author.get("tags") {
            Some(Value::Array(tags)) => tags
                .values()
                .filter_map(|tag| match tag {
                    Value::Ext(value::Ext::Document(tag)) => Some(tag.id().to_owned()),
                    _ => None,
                })
                .collect(),
            _ => panic!("tags are a list"),
        };
        assert_eq!(tags, ["t3", "t1"]);
        assert_eq!(author.document("profile").unwrap().id(), "pr1");
        assert_eq!(author.document("agent").unwrap().id(), "ag1");
        assert_eq!(author.document("publisher").unwrap().id(), "pu1");
        assert_eq!(author.document("editor").unwrap().get("authors"), None);
    });
}

#[test]
fn a_request_without_fan_out_reads_one_relationship_at_a_time() {
    block_on(async {
        let spy = Spy::memory();
        let db = library(&spy).await;
        let (alone, ..) = read(&db, &spy, 1).await;

        db.set_fan_out(0);
        let (capped, _, most, _) = read(&db, &spy, 8).await;
        assert_eq!(capped, alone);
        assert_eq!(most, 1);

        db.set_fan_out(1);
        let (paired, _, most, _) = read(&db, &spy, 8).await;
        assert_eq!(paired, alone);
        assert_eq!(most, 2);
    });
}

#[test]
fn nested_selects_populate_alike_when_read_together() {
    block_on(async {
        let spy = Spy::memory();
        let db = library(&spy).await;
        let queries = vec![Query::select(["name", "books.name", "books.reviews.*", "tags.name", "profile.*"])];
        spy.read_concurrency.store(1, Ordering::SeqCst);
        let alone = db.get_document("authors", "a1", queries.clone(), false).await.unwrap();
        spy.read_concurrency.store(8, Ordering::SeqCst);
        let together = db.get_document("authors", "a1", queries, false).await.unwrap();
        assert_eq!(shape(&[together]), shape(&[alone]));
    });
}

/// The ids of the documents under `key` of `document`.
fn held(document: &Document, key: &str) -> Vec<String> {
    match document.get(key) {
        Some(Value::Array(items)) => items
            .values()
            .filter_map(|item| match item {
                Value::Ext(value::Ext::Document(d)) => Some(d.id().to_owned()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

// The pooled path production runs (a pool's `read_concurrency()` of 2) against the one-by-one path PHP runs: on
// every relationship type over two levels, the same documents in the same order, with the reviews the reader may not
// read left out of both.
#[test]
fn a_pooled_population_reads_as_the_one_by_one_population() {
    block_on(async {
        let spy = Spy::memory();
        let db = library(&spy).await;

        let (alone, alone_finds, alone_most, _) = read(&db, &spy, 1).await;
        let (pooled, pooled_finds, pooled_most, _) = read(&db, &spy, 2).await;
        assert_eq!(pooled, alone);
        assert_eq!(pooled_finds, alone_finds);
        assert_eq!((alone_most, pooled_most), (1, 2));

        spy.read_concurrency.store(2, Ordering::SeqCst);
        let author = db.get_document("authors", "a1", Vec::new(), false).await.unwrap();
        let books = match author.get("books") {
            Some(Value::Array(books)) => books
                .values()
                .filter_map(|book| match book {
                    Value::Ext(value::Ext::Document(book)) => Some(book.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            _ => panic!("books are a list"),
        };
        assert_eq!(books.iter().map(|b| b.id().to_owned()).collect::<Vec<_>>(), ["b1", "b2"]);
        assert_eq!(held(&books[0], "reviews"), ["r1"]);
        assert_eq!(held(&books[1], "reviews"), ["r3"]);
        assert_eq!(held(&books[0], "tags"), ["t1", "t2"]);
        assert_eq!(held(&author, "tags"), ["t3", "t1"]);
    });
}

/// The finds and the time of a getDocument on the fixture, one relationship
/// at a time and together; `cargo test -p utopia-database --lib
/// population_reads::timing -- --ignored --nocapture` prints them.
#[test]
#[ignore = "prints timings"]
fn timing() {
    block_on(async {
        let spy = Spy::memory();
        let db = library(&spy).await;
        for (label, concurrency) in [("one by one", 1), ("together", 8)] {
            let mut samples = Vec::new();
            let mut finds = 0;
            for _ in 0..20 {
                spy.read_concurrency.store(concurrency, Ordering::SeqCst);
                spy.find_millis.store(ROUND_TRIP, Ordering::SeqCst);
                spy.reset();
                let started = Instant::now();
                db.get_document("authors", "a1", Vec::new(), false).await.unwrap();
                samples.push(started.elapsed());
                finds = spy.finds.load(Ordering::SeqCst);
            }
            samples.sort();
            println!(
                "{label}: {finds} finds, most at once {}, median {:?}",
                spy.most_finding.load(Ordering::SeqCst),
                samples[samples.len() / 2]
            );
        }
    });
}
