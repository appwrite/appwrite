//! Group C of the upsert races: relationships. A relationship an upsert
//! leaves out keeps its links as stored when it writes: on a side that
//! stores the related id, the id its locked row stores, and on a side that
//! stores nothing, no link at all, never the links it read of the related
//! documents.
//!
//! PHP: `tests/unit/Documents/UpsertRaceTest.php`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::{Interleaving, Race, Read, Upsert, connect, document, peer, string};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::testing::block_on;
use crate::database::{BATCH_SIZE, Database, Hook};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::hook::permissions::Permissions;
use crate::hook::relationships::Relationships;
use crate::permission::{Permission, PermissionType};
use crate::relationship::{Relationship, RelationshipDeleteAction, RelationshipType};
use crate::role::Role;
use crate::value::{Array, Value, as_document, as_str, list};

const TEAMS: &str = "teams";

const MEMBERS: &str = "members";

const TEAM: &str = "team";

const DEADLOCK: &str = "Deadlock found when trying to get lock";

/// Where a relationship is declared, the collection an upsert leaves it out
/// of, and its key there.
struct Side {
    name: &'static str,
    declared: &'static str,
    relationship: fn() -> Relationship,
    upserted: &'static str,
    key: &'static str,
}

impl Side {
    /// The collection of the documents the upserted side links to.
    fn related(&self) -> &'static str {
        if self.upserted == TEAMS { MEMBERS } else { TEAMS }
    }
}

/// A side of a relationship between `teams` and `members` that stores the
/// related id, in each relationship that has one.
const STORING: [Side; 5] = [
    Side {
        name: "one-to-many, child",
        declared: TEAMS,
        relationship: || Relationship::one_to_many(MEMBERS).key(MEMBERS).two_way(true).two_way_key(TEAM),
        upserted: MEMBERS,
        key: TEAM,
    },
    Side {
        name: "many-to-one, parent",
        declared: MEMBERS,
        relationship: || Relationship::many_to_one(TEAMS).key(TEAM).two_way(true).two_way_key(MEMBERS),
        upserted: MEMBERS,
        key: TEAM,
    },
    Side {
        name: "one-way one-to-one, parent",
        declared: MEMBERS,
        relationship: || Relationship::one_to_one(TEAMS).key(TEAM),
        upserted: MEMBERS,
        key: TEAM,
    },
    Side {
        name: "two-way one-to-one, parent",
        declared: MEMBERS,
        relationship: || Relationship::one_to_one(TEAMS).key(TEAM).two_way(true).two_way_key(MEMBERS),
        upserted: MEMBERS,
        key: TEAM,
    },
    Side {
        name: "two-way one-to-one, child",
        declared: MEMBERS,
        relationship: || Relationship::one_to_one(TEAMS).key(TEAM).two_way(true).two_way_key(MEMBERS),
        upserted: TEAMS,
        key: MEMBERS,
    },
];

/// A side of a relationship between `teams` and `members` that stores
/// nothing, upserted as a team linking many members.
const LINKING: [Side; 4] = [
    Side {
        name: "one-to-many, parent",
        declared: TEAMS,
        relationship: || Relationship::one_to_many(MEMBERS).key(MEMBERS).two_way(true).two_way_key(TEAM),
        upserted: TEAMS,
        key: MEMBERS,
    },
    Side {
        name: "many-to-one, child",
        declared: MEMBERS,
        relationship: || Relationship::many_to_one(TEAMS).key(TEAM).two_way(true).two_way_key(MEMBERS),
        upserted: TEAMS,
        key: MEMBERS,
    },
    Side {
        name: "many-to-many, parent",
        declared: TEAMS,
        relationship: || Relationship::many_to_many(MEMBERS).key(MEMBERS).two_way(true).two_way_key(TEAM),
        upserted: TEAMS,
        key: MEMBERS,
    },
    Side {
        name: "many-to-many, child",
        declared: MEMBERS,
        relationship: || Relationship::many_to_many(TEAMS).key(TEAM).two_way(true).two_way_key(MEMBERS),
        upserted: TEAMS,
        key: MEMBERS,
    },
];

/// The one-to-many relationship of PHP's fixture: a team's `members`, and
/// each member's `team`.
const ONE_TO_MANY: &Side = &LINKING[0];

/// A database over a new engine with `teams` and `members` (`name`),
/// related by `side`'s relationship, its peer, and the engine. Both
/// databases run the relationships hook.
///
/// PHP: `UpsertRaceTest::relatedDatabase()`.
async fn related(side: &Side) -> Race {
    let engine = Interleaving::sqlite().await;
    let namespace = format!("upsert_race_{}", crate::id::unique().expect("an id"));
    let database = connect(engine.spy().clone(), &namespace, false);
    database.add_hook(Hook::write(Arc::new(Permissions::new()))).expect("the permissions hook is added");
    database
        .add_hook(Hook::Relationships(Arc::new(Relationships::default())))
        .expect("the relationships hook is added");
    database.create(None).await.expect("the database is created");
    let any = Role::any();
    for collection in [TEAMS, MEMBERS] {
        let definition = Collection::create(
            collection,
            collection,
            vec![Attribute::string("name", 32)],
            Vec::new(),
            Some(vec![
                Permission::create(&any),
                Permission::read(&any),
                Permission::update(&any),
                Permission::delete(&any),
            ]),
            false,
            Array::new(),
        )
        .expect("a collection");
        database.create_collection(definition).await.expect("the collection is created");
    }
    let relationship = (side.relationship)().on_delete(RelationshipDeleteAction::SetNull);
    database.create_relationship(side.declared, relationship).await.expect("the relationship is created");
    let peer = peer(&engine, &database);
    peer.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).expect("the peer's relationships hook");
    Race { database, engine, peer }
}

/// The ids of `value`'s documents or ids, sorted: of a list, or of one.
///
/// PHP: `UpsertRaceTest::ids()`.
fn ids(value: Option<&Value>) -> Vec<String> {
    let items: Vec<&Value> = match value {
        Some(Value::Array(items)) => items.values().collect(),
        Some(single) => vec![single],
        None => Vec::new(),
    };
    let mut ids: Vec<String> = items
        .into_iter()
        .filter_map(|item| as_document(item).map(|document| document.id()).or_else(|| as_str(item)))
        .map(str::to_owned)
        .collect();
    ids.sort();
    ids
}

/// The ids of `documents`, sorted.
fn ids_of(documents: &[Document]) -> Vec<String> {
    let mut ids: Vec<String> = documents.iter().map(|document| document.id().to_owned()).collect();
    ids.sort();
    ids
}

fn named(id: &str) -> Document {
    document(vec![("$id", string(id)), ("name", string(id))])
}

/// Runs `upsert`, inside a transaction of `database` when `enclosed`.
async fn enclose<F>(database: &Database, enclosed: bool, upsert: impl Fn() -> F + Send + Sync) -> Result<()>
where
    F: Future<Output = Result<()>> + Send,
{
    if enclosed { database.with_transaction(&upsert).await } else { upsert().await }
}

/// The value linking a member to `team`, or to none, as `side` stores it.
fn member_link(side: &Side, team: Option<&str>) -> Value {
    let many = (side.relationship)().kind == RelationshipType::ManyToMany;
    match (team, many) {
        (Some(team), true) => list([string(team)]),
        (None, true) => list([]),
        (Some(team), false) => string(team),
        (None, false) => Value::Null,
    }
}

/// PHP: `UpsertRaceTest::testARetriedUpsertStoresItsRelatedDocumentsOnce`.
#[test]
fn a_retried_upsert_stores_its_related_documents_once() {
    block_on(async {
        for upsert in Upsert::ALL {
            let context = format!("{upsert:?}");
            let Race { database, engine, .. } = related(ONE_TO_MANY).await;
            database
                .create_document(TEAMS, document(vec![("$id", string(TEAM)), ("name", string("old"))]))
                .await
                .expect("the team is created");
            let failed = Arc::new(AtomicBool::new(false));
            let flag = failed.clone();
            engine.before_upsert(Box::pin(async move {
                flag.store(true, Ordering::SeqCst);
                Err(Error::contention(DEADLOCK))
            }));

            let team = document(vec![
                ("$id", string(TEAM)),
                ("name", string("renamed")),
                (MEMBERS, list([Value::from(named("first")), Value::from(named("second"))])),
            ]);
            upsert.run(&database, TEAMS, team).await.expect("the retry is written");

            assert!(failed.load(Ordering::SeqCst), "{context}: the first attempt failed at its write");
            let team = database.get_document(TEAMS, TEAM, Vec::new(), false).await.expect("the team is read");
            assert_eq!(team.get("name").and_then(as_str), Some("renamed"), "{context}: the retry writes the parent");
            assert_eq!(ids(team.get(MEMBERS)), ["first", "second"], "{context}: the parent relates each member once");
            let members =
                database.find(MEMBERS, Vec::new(), PermissionType::Read).await.expect("the members are found");
            assert_eq!(
                ids_of(&members),
                ["first", "second"],
                "{context}: each member is stored once, none missing and none duplicated"
            );
            for member in &members {
                assert_eq!(
                    member.get("name").and_then(as_str),
                    Some(member.id()),
                    "{context}: the member keeps the attributes it was given"
                );
                assert_eq!(ids(member.get(TEAM)), [TEAM], "{context}: the member relates back to the parent");
            }
        }
    });
}

/// PHP: `Database::upsertBatch()`, which skips relationships in the existence read, as it populates the locked rows.
#[test]
fn an_upsert_reads_related_documents_only_for_the_rows_it_locked() {
    block_on(async {
        let Race { database, engine, .. } = related(ONE_TO_MANY).await;
        database.create_document(MEMBERS, named("first")).await.expect("the member is created");
        let team = document(vec![("$id", string(TEAM)), ("name", string("old")), (MEMBERS, list([string("first")]))]);
        database.create_document(TEAMS, team).await.expect("the team is created");
        engine.forget_reads();

        let team = document(vec![("$id", string(TEAM)), ("name", string("renamed"))]);
        database.upsert_documents(TEAMS, vec![team], BATCH_SIZE, None, None).await.expect("the upsert is written");

        let reads = engine.reads();
        let locked = reads.iter().position(|read| read.collection == TEAMS && read.locked).expect("the team is locked");
        let related = |reads: &[Read]| reads.iter().filter(|read| read.collection == MEMBERS).count();
        assert_eq!(related(&reads[..locked]), 0, "The existence read populates nothing: {reads:?}");
        assert!(related(&reads[locked..]) > 0, "The locked team is populated: {reads:?}");
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertLeavingOutARelationshipKeepsTheLinksAConcurrentWriteMade`, on PHP's
/// one-to-many parent and on each other side that stores nothing.
#[test]
fn an_upsert_leaving_out_a_relationship_keeps_the_links_a_concurrent_write_made() {
    block_on(async {
        for side in &LINKING {
            for enclosed in [false, true] {
                let context = format!("{}, enclosed {enclosed}", side.name);
                let Race { database, engine, peer } = related(side).await;
                for member in ["replaced", "replacement"] {
                    database.create_document(MEMBERS, named(member)).await.expect("the member is created");
                }
                let team = document(vec![
                    ("$id", string(TEAM)),
                    ("name", string("old")),
                    (side.key, list([string("replaced")])),
                ]);
                database.create_document(TEAMS, team).await.expect("the team is created");
                let fired = Arc::new(AtomicBool::new(false));
                let flag = fired.clone();
                let (unlinked, linked) = (member_link(side, None), member_link(side, Some(TEAM)));
                let pending = Mutex::new(Some((peer, unlinked, linked)));
                engine.after_find(move |reads: &[Read]| {
                    let last = reads.last()?;
                    let team = reads.iter().rev().find(|read| read.collection == TEAMS)?;
                    if last.collection != MEMBERS || !team.locked {
                        return None;
                    }
                    let (peer, unlinked, linked) = pending.lock().unwrap_or_else(PoisonError::into_inner).take()?;
                    flag.store(true, Ordering::SeqCst);
                    Some(Box::pin(async move {
                        peer.update_document(MEMBERS, "replaced", document(vec![(TEAM, unlinked)])).await?;
                        peer.update_document(MEMBERS, "replacement", document(vec![(TEAM, linked)])).await.map(drop)
                    }))
                });

                enclose(&database, enclosed, || async {
                    let team = document(vec![("$id", string(TEAM)), ("name", string("renamed"))]);
                    database.upsert_documents(TEAMS, vec![team], BATCH_SIZE, None, None).await.map(drop)
                })
                .await
                .expect("the upsert is written");

                assert!(
                    fired.load(Ordering::SeqCst),
                    "{context}: the concurrent write replaced the member after the upsert read the team's members"
                );
                let team = database.get_document(TEAMS, TEAM, Vec::new(), false).await.expect("the team is read");
                assert_eq!(team.get("name").and_then(as_str), Some("renamed"), "{context}");
                assert_eq!(
                    ids(team.get(side.key)),
                    ["replacement"],
                    "{context}: the member the concurrent write linked stays linked"
                );
                let replaced =
                    database.get_document(MEMBERS, "replaced", Vec::new(), false).await.expect("the member is read");
                assert!(ids(replaced.get(TEAM)).is_empty(), "{context}: the member it unlinked stays unlinked");
            }
        }
    });
}

/// PHP: `UpsertRaceTest::testAnUpsertLeavingOutARelationshipKeepsALinkToADocumentItCannotRead`, on PHP's
/// one-to-many child and on each other side that stores the related id, for both upserts.
#[test]
fn an_upsert_leaving_out_a_relationship_keeps_a_link_to_a_document_it_cannot_read() {
    block_on(async {
        for side in &STORING {
            for upsert in Upsert::ALL {
                for enclosed in [false, true] {
                    let context = format!("{}, {upsert:?}, enclosed {enclosed}", side.name);
                    let Race { database, .. } = related(side).await;
                    database.create_document(side.related(), named("linked")).await.expect("the link is created");
                    let stored = document(vec![
                        ("$id", string("stored")),
                        ("name", string("stored")),
                        (side.key, string("linked")),
                    ]);
                    database.create_document(side.upserted, stored).await.expect("the linking document is created");
                    database
                        .skip_relationships(database.delete_document(side.related(), "linked"))
                        .await
                        .expect("the linked document is deleted, leaving the link stored");

                    enclose(&database, enclosed, || async {
                        let renamed = document(vec![("$id", string("stored")), ("name", string("renamed"))]);
                        upsert.run(&database, side.upserted, renamed).await
                    })
                    .await
                    .expect("the upsert is written");

                    let stored = database
                        .skip_relationships(database.get_document(side.upserted, "stored", Vec::new(), false))
                        .await
                        .expect("the linking document is read");
                    assert_eq!(stored.get("name").and_then(as_str), Some("renamed"), "{context}");
                    assert_eq!(
                        stored.get(side.key).and_then(as_str),
                        Some("linked"),
                        "{context}: the stored link to a document the upsert could not read is kept"
                    );
                }
            }
        }
    });
}
