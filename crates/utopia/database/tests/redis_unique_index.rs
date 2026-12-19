//! Ported from utopia-php/database 10.5.2 `tests/unit/Adapter/RedisUniqueIndexTest.php`,
//! against a real Redis, at the adapter level: PHP drives most of these
//! through a `Database`; the adapter calls it makes (`updateDocuments`,
//! `upsertDocuments` with each change's stored document, `createDocument`,
//! `deleteCollection`, `getSizeOfCollection`, `find` under a reader's
//! roles) are made here directly. The sizing tests refuse `MEMORY USAGE`, as
//! PHP's fake client does, so sizes are the bytes of each key and its
//! content.

#![cfg(feature = "redis")]

mod redis_probe;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use redis::aio::MultiplexedConnection;
use redis_probe::{Content, Probe, collection, doc, namespace, raw, snapshot};
use serde_json::json;
use utopia_database::adapter::Find;
use utopia_database::adapter::redis::Redis;
use utopia_database::attribute::Attribute;
use utopia_database::value::{Array, Value};
use utopia_database::{Adapter, Authorization, Change, Collection, Database, Document, Index, Kind};

const USERS: &str = "users";
const NOTES: &str = "notes";
const PLAYERS: &str = "players";
const PLAYER: &str = "player";
const NOTE: &str = "note";
const KEY_SEGMENT: &str = "doc";
const TENANT: i64 = 5;
const OTHER_TENANT: i64 = 6;

async fn database(probe: &Probe, ns: &str) -> Redis<Probe> {
    let adapter = redis_probe::adapter(probe, "redis_unique", ns).await;
    let authorization = Authorization::new(true);
    authorization.add_role("any");
    adapter.set_authorization(Arc::new(authorization));
    adapter
}

async fn create_users(adapter: &Redis<Probe>) {
    adapter.create_collection(USERS, &[Attribute::string("email", 128)], &[]).await.unwrap();
    let index = Index::unique("emailUnique", ["email"], vec![Some(128)], vec![]).unwrap();
    adapter.create_index(USERS, &index, &[], &[]).await.unwrap();
}

fn user(id: &str, email: &str) -> Document {
    doc(json!({"$id": id, "email": email, "$permissions": []}))
}

async fn users_database(probe: &Probe) -> Redis<Probe> {
    let adapter = database(probe, &namespace("unique_users")).await;
    create_users(&adapter).await;
    for id in ["first", "second", "third"] {
        adapter.create_document(&collection(USERS), user(id, &format!("{id}@example.test"))).await.unwrap();
    }
    adapter
}

/// The stored emails, sorted; the users collection has no document
/// security, so the database reads it without the document permissions.
async fn emails(adapter: &Redis<Probe>) -> Vec<String> {
    let authorization = adapter.authorization();
    let mut emails: Vec<String> = authorization
        .skip(adapter.find(&collection(USERS), vec![], Find { limit: None, ..Find::default() }))
        .await
        .unwrap()
        .iter()
        .map(|d| d.get("email").map(utopia_database::value::to_text).unwrap_or_default())
        .collect();
    emails.sort();
    emails
}

async fn stored(adapter: &Redis<Probe>, id: &str) -> Document {
    adapter.get_document(&collection(USERS), id, vec![], false).await.unwrap()
}

fn assert_unique(e: utopia_database::Error) {
    assert_eq!(e.kind(), Kind::Unique);
    assert_eq!(e.message(), "Unique index violation");
}

/// The upsert of `id`'s email, onto the stored document (empty when it
/// creates it), as `Database::upsertDocuments()` passes it.
async fn upsert(adapter: &Redis<Probe>, id: &str, email: &str) -> Change {
    Change::new(stored(adapter, id).await, user(id, email))
}

#[utopia_async::test]
async fn test_update_documents_rejects_a_duplicate_unique_value() {
    let probe = probe_or_skip!();
    let adapter = users_database(&probe).await;
    let second = stored(&adapter, "second").await;

    let e = adapter
        .update_documents(&collection(USERS), &doc(json!({"email": "first@example.test"})), vec![second.clone()], &[])
        .await
        .unwrap_err();
    assert_unique(e);

    assert_eq!(emails(&adapter).await, ["first@example.test", "second@example.test", "third@example.test"]);
    let update = |email: &str| doc(json!({"email": email}));
    assert_eq!(
        adapter
            .update_documents(&collection(USERS), &update("second@example.test"), vec![second.clone()], &[])
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        adapter.update_documents(&collection(USERS), &update("renamed@example.test"), vec![second], &[]).await.unwrap(),
        1
    );
    assert_eq!(emails(&adapter).await, ["first@example.test", "renamed@example.test", "third@example.test"]);
}

#[utopia_async::test]
async fn test_upsert_rejects_a_duplicate_unique_value() {
    let probe = probe_or_skip!();
    let adapter = users_database(&probe).await;
    let upserts = adapter.upserts().unwrap();

    let e = upserts
        .upsert_documents(&collection(USERS), vec![upsert(&adapter, "second", "first@example.test").await], None)
        .await;
    assert_unique(e.unwrap_err());

    assert_eq!(emails(&adapter).await, ["first@example.test", "second@example.test", "third@example.test"]);
    let written = upserts
        .upsert_documents(&collection(USERS), vec![upsert(&adapter, "second", "renamed@example.test").await], None)
        .await
        .unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!(emails(&adapter).await, ["first@example.test", "renamed@example.test", "third@example.test"]);
}

/// PHP: `testACreateFailsWhenAnotherWriterStoredTheDocumentAfterItWasReadAsMissing`.
#[utopia_async::test]
async fn test_a_create_fails_when_another_writer_stored_the_document_after_it_was_read_as_missing() {
    let probe = probe_or_skip!();
    let adapter = users_database(&probe).await;
    probe.before_next_set("stored by another writer");

    let e = adapter
        .upserts()
        .unwrap()
        .upsert_documents(
            &collection(USERS),
            vec![Change::new(Document::empty(), user("fourth", "fourth@example.test"))],
            None,
        )
        .await
        .expect_err("A create must fail when its document was stored after the create read it as missing");
    assert_eq!(e.kind(), Kind::Duplicate);
    assert_eq!(e.message(), "Document already exists");

    let planted = probe.planted().unwrap_or_default();
    assert!(
        planted.contains("fourth"),
        "The other writer stored the document the create was about to write: {planted}"
    );
    let content: Option<String> = raw(&probe, redis::cmd("GET").arg(&planted)).await;
    assert_eq!(
        content.as_deref(),
        Some("stored by another writer"),
        "The document another writer stored is not overwritten"
    );
}

/// The players collection, through a database, holding an active player
/// with a score of 1.
async fn players_database(probe: &Probe, ns: &str) -> Database {
    let authorization = Authorization::new(true);
    authorization.disable();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(Arc::new(Redis::new(probe.clone())), cache);
    database.set_authorization(Arc::new(authorization));
    database.set_database("redis_unique").set_namespace(ns);
    database.create(None).await.unwrap();
    let players = Collection::create(
        PLAYERS,
        "",
        vec![Attribute::integer("score"), Attribute::string("status", 16)],
        vec![],
        Some(vec!["create(\"any\")".to_owned(), "read(\"any\")".to_owned(), "update(\"any\")".to_owned()]),
        false,
        Array::new(),
    )
    .unwrap();
    database.create_collection(players).await.unwrap();
    database.create_document(PLAYERS, doc(json!({"$id": PLAYER, "score": 1, "status": "active"}))).await.unwrap();
    database
}

/// The player's stored key.
fn player_key(ns: &str) -> String {
    format!("utopia:{ns}:redis_unique:doc:{PLAYERS}:{PLAYER}")
}

/// Another writer bans the player (`ban()`).
async fn ban(mut connection: MultiplexedConnection, ns: String) {
    let key = player_key(&ns);
    let stored: String = redis::cmd("GET").arg(&key).query_async(&mut connection).await.unwrap();
    let mut player: serde_json::Value = serde_json::from_str(&stored).unwrap();
    player["status"] = json!("banned");
    let _: () = redis::cmd("SET").arg(&key).arg(player.to_string()).query_async(&mut connection).await.unwrap();
}

/// Scores the player 2 through the database, and checks the score and the
/// ban another writer made meanwhile both hold.
async fn assert_an_upsert_keeps_the_ban(probe: &Probe, database: &Database) {
    database.upsert_document(PLAYERS, doc(json!({"$id": PLAYER, "score": 2}))).await.unwrap();

    assert!(probe.raced(), "The concurrent write ran");
    let player = database.get_document(PLAYERS, PLAYER, vec![], false).await.unwrap();
    assert_eq!(player.get("score"), Some(&Value::Int(2)));
    assert_eq!(
        player.get("status"),
        Some(&redis_probe::s("banned")),
        "The upsert must not revert a write made after it read the document"
    );
}

/// PHP: `testAnUpsertKeepsAConcurrentWriteToAnAttributeItLeavesOut` (between the upsert's read and its write).
#[utopia_async::test]
async fn test_an_upsert_keeps_a_concurrent_write_made_between_its_read_and_its_write() {
    let probe = probe_or_skip!();
    let ns = namespace("unique_players");
    let database = players_database(&probe, &ns).await;
    let racing = ns.clone();
    probe.before_next_write(move |connection, _| ban(connection, racing));

    assert_an_upsert_keeps_the_ban(&probe, &database).await;
}

/// PHP: `testAnUpsertKeepsAConcurrentWriteToAnAttributeItLeavesOut` (between the locked read and the upsert's own read).
#[utopia_async::test]
async fn test_an_upsert_keeps_a_concurrent_write_made_between_the_locked_read_and_its_own_read() {
    let probe = probe_or_skip!();
    let ns = namespace("unique_players");
    let database = players_database(&probe, &ns).await;
    let racing = ns.clone();
    probe.before_next_read(&format!(":{PLAYERS}:{PLAYER}"), move |connection, _| ban(connection, racing));

    assert_an_upsert_keeps_the_ban(&probe, &database).await;
}

/// PHP: `testAnUpsertCreatesADocumentDeletedBetweenItsReadAndItsWriteAnew`.
#[utopia_async::test]
async fn test_an_upsert_creates_a_document_deleted_between_its_read_and_its_write_anew() {
    let probe = probe_or_skip!();
    let ns = namespace("unique_players");
    let database = players_database(&probe, &ns).await;
    let racing = ns.clone();
    probe.before_next_write(move |mut connection, key| async move {
        let _: i64 = redis::cmd("DEL").arg(&key).query_async(&mut connection).await.unwrap();
        let indexes: Vec<String> = redis::cmd("KEYS")
            .arg(format!("utopia:{racing}:*:idx:{PLAYERS}"))
            .query_async(&mut connection)
            .await
            .unwrap();
        for index in indexes {
            let _: i64 = redis::cmd("SREM").arg(index).arg(PLAYER).query_async(&mut connection).await.unwrap();
        }
    });

    database.upsert_document(PLAYERS, doc(json!({"$id": PLAYER, "score": 2}))).await.unwrap();

    assert!(probe.raced(), "The concurrent delete ran");
    let player = database.get_document(PLAYERS, PLAYER, vec![], false).await.unwrap();
    assert_eq!(player.get("score"), Some(&Value::Int(2)));
    assert!(
        matches!(player.get("status"), None | Some(Value::Null)),
        "The upsert must create the deleted document from what it was given, not restore what was deleted"
    );
}

/// PHP: `testAnUpdateFailsWithNothingWrittenWhenItsDocumentChangedAfterItWasRead`.
#[utopia_async::test]
async fn test_an_update_fails_with_nothing_written_when_its_document_changed_after_it_was_read() {
    let probe = probe_or_skip!();
    let ns = namespace("unique_players");
    let database = players_database(&probe, &ns).await;
    database.create_document(PLAYERS, doc(json!({"$id": "other", "score": 1, "status": "active"}))).await.unwrap();
    let player = database.get_document(PLAYERS, PLAYER, vec![], false).await.unwrap();
    let other = database.get_document(PLAYERS, "other", vec![], false).await.unwrap();
    let other_key = format!("utopia:{ns}:redis_unique:doc:{PLAYERS}:other");
    let before: Option<String> = raw(&probe, redis::cmd("GET").arg(&other_key)).await;
    let racing = ns.clone();
    probe.before_next_write(move |connection, _| ban(connection, racing));
    let scored = |document: &Document| {
        let mut scored = document.clone();
        scored.set("score", Value::Int(5)).unwrap();
        scored
    };

    let e = database
        .adapter()
        .upserts()
        .unwrap()
        .upsert_documents(
            &collection(PLAYERS),
            vec![Change::new(other.clone(), scored(&other)), Change::new(player.clone(), scored(&player))],
            None,
        )
        .await
        .expect_err("An upsert must not write over a document changed since it read it");
    assert_eq!(e.kind(), Kind::Contention);

    let banned: String = raw(&probe, redis::cmd("GET").arg(player_key(&ns))).await;
    assert!(banned.contains("banned"), "The concurrent write is kept: {banned}");
    let after: Option<String> = raw(&probe, redis::cmd("GET").arg(&other_key)).await;
    assert_eq!(after, before, "No document of the batch is written");
}

#[utopia_async::test]
async fn test_a_create_fails_when_its_document_is_already_stored() {
    let probe = probe_or_skip!();
    let adapter = users_database(&probe).await;
    let before = stored(&adapter, "second").await;

    let e = adapter
        .upserts()
        .unwrap()
        .upsert_documents(
            &collection(USERS),
            vec![Change::new(Document::empty(), user("second", "renamed@example.test"))],
            None,
        )
        .await
        .expect_err("A create must fail when its document is already stored");
    assert_eq!(e.kind(), Kind::Duplicate);
    assert_eq!(e.message(), "Document already exists");

    assert_eq!(stored(&adapter, "second").await, before, "The stored document is not merged onto");
    assert_eq!(emails(&adapter).await, ["first@example.test", "second@example.test", "third@example.test"]);
}

#[utopia_async::test]
async fn test_a_batch_cannot_collide_with_itself() {
    let probe = probe_or_skip!();
    let adapter = users_database(&probe).await;
    let batch = vec![stored(&adapter, "second").await, stored(&adapter, "third").await];

    let e = adapter
        .update_documents(&collection(USERS), &doc(json!({"email": "shared@example.test"})), batch, &[])
        .await
        .unwrap_err();
    assert_unique(e);

    let e = adapter
        .upserts()
        .unwrap()
        .upsert_documents(
            &collection(USERS),
            vec![
                upsert(&adapter, "second", "shared@example.test").await,
                upsert(&adapter, "third", "shared@example.test").await,
            ],
            None,
        )
        .await
        .unwrap_err();
    assert_unique(e);

    assert_eq!(emails(&adapter).await, ["first@example.test", "second@example.test", "third@example.test"]);
}

#[utopia_async::test]
async fn test_an_upsert_batch_reads_the_stored_documents_once_for_its_unique_checks() {
    let probe = probe_or_skip!();
    let adapter = users_database(&probe).await;
    let upserts = adapter.upserts().unwrap();
    let change = upsert(&adapter, "first", "first-moved@example.test").await;
    let start = probe.member_reads();
    let written = upserts.upsert_documents(&collection(USERS), vec![change], None).await.unwrap();
    assert_eq!(written.len(), 1);
    let single = probe.member_reads() - start;

    let batch = vec![
        upsert(&adapter, "third", "moved@example.test").await,
        upsert(&adapter, "second", "renamed@example.test").await,
        upsert(&adapter, "fourth", "fourth@example.test").await,
        upsert(&adapter, "fifth", "fifth@example.test").await,
    ];
    let start = probe.member_reads();
    let written = upserts.upsert_documents(&collection(USERS), batch, None).await.unwrap();
    assert_eq!(written.len(), 4);

    assert_eq!(
        probe.member_reads() - start,
        single,
        "The unique checks must read the collection once per batch, not once per document"
    );
    assert_eq!(
        emails(&adapter).await,
        [
            "fifth@example.test",
            "first-moved@example.test",
            "fourth@example.test",
            "moved@example.test",
            "renamed@example.test"
        ]
    );
}

#[utopia_async::test]
async fn test_an_upsert_batch_checks_each_document_against_the_ones_before_it() {
    let probe = probe_or_skip!();
    let adapter = users_database(&probe).await;
    let upserts = adapter.upserts().unwrap();

    let e = upserts
        .upsert_documents(
            &collection(USERS),
            vec![
                upsert(&adapter, "fourth", "second@example.test").await,
                upsert(&adapter, "second", "renamed@example.test").await,
            ],
            None,
        )
        .await
        .unwrap_err();
    assert_unique(e);
    assert_eq!(emails(&adapter).await, ["first@example.test", "second@example.test", "third@example.test"]);

    let written = upserts
        .upsert_documents(
            &collection(USERS),
            vec![
                upsert(&adapter, "second", "renamed@example.test").await,
                upsert(&adapter, "fourth", "second@example.test").await,
            ],
            None,
        )
        .await
        .unwrap();
    assert_eq!(written.len(), 2);
    assert_eq!(
        emails(&adapter).await,
        ["first@example.test", "renamed@example.test", "second@example.test", "third@example.test"]
    );
}

#[utopia_async::test]
async fn test_tenant_per_document_checks_the_documents_tenant() {
    let probe = probe_or_skip!();
    let adapter = database(&probe, &namespace("unique_tenants")).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Null);
    adapter.set_tenant_per_document(true);
    create_users(&adapter).await;
    let tenanted = |id: &str, tenant: i64| {
        doc(json!({"$id": id, "email": "taken@example.test", "$permissions": [], "$tenant": tenant}))
    };

    adapter.create_document(&collection(USERS), tenanted("first", TENANT)).await.unwrap();

    let e = adapter.create_document(&collection(USERS), tenanted("second", TENANT)).await.unwrap_err();
    assert_unique(e);

    adapter.create_document(&collection(USERS), tenanted("second", OTHER_TENANT)).await.unwrap();

    for tenant in [TENANT, OTHER_TENANT] {
        adapter.set_tenant(Value::Int(tenant));
        assert_eq!(emails(&adapter).await, ["taken@example.test"]);
    }
}

/// The notes collection with a note readable by alice and bob, under
/// shared tables (tenant 5) or not.
async fn notes_database(probe: &Probe, shared_tables: bool) -> (Redis<Probe>, String) {
    let ns = namespace("unique_notes");
    let adapter = database(probe, &ns).await;
    adapter.set_shared_tables(shared_tables);
    if shared_tables {
        adapter.set_tenant(Value::Int(TENANT));
    }
    adapter.create_collection(NOTES, &[Attribute::string("title", 64)], &[]).await.unwrap();
    adapter
        .create_document(&collection(NOTES), readers(NOTE, &["alice", "bob"], "kept", shared_tables.then_some(TENANT)))
        .await
        .unwrap();
    (adapter, ns)
}

fn readers(id: &str, readers: &[&str], title: &str, tenant: Option<i64>) -> Document {
    let permissions: Vec<String> = readers.iter().map(|r| format!("read(\"user:{r}\")")).collect();
    let mut document = json!({"$id": id, "$permissions": permissions, "title": title});
    if let Some(tenant) = tenant {
        document["$tenant"] = json!(tenant);
    }
    doc(document)
}

async fn readable_by(adapter: &Redis<Probe>, reader: &str) -> Vec<String> {
    let authorization = adapter.authorization();
    let roles = authorization.role_names();
    authorization.clean_roles();
    authorization.add_role(&format!("user:{reader}"));
    let found = adapter.find(&collection(NOTES), vec![], Find::default()).await;
    authorization.clean_roles();
    for role in roles {
        authorization.add_role(&role);
    }
    found.unwrap().iter().map(|d| d.id().to_owned()).collect()
}

/// The keys a collection owns that exist (`keysOf()`).
async fn keys_of(probe: &Probe, ns: &str, shared_tables: bool, collection: &str) -> Vec<String> {
    let prefix = format!("utopia:{ns}:redis_unique:");
    let tenant = if shared_tables { format!("t:{TENANT}:") } else { String::new() };
    let mut owned = vec![
        format!("{prefix}meta:{collection}"),
        format!("{prefix}grants:{collection}"),
        format!("{prefix}idx:{tenant}{collection}"),
        format!("{prefix}seq:{tenant}{collection}"),
        format!("{prefix}doc:{tenant}{collection}:{NOTE}"),
        format!("{prefix}perm:{tenant}doc:{collection}:{NOTE}"),
    ];
    for letter in ["r", "c", "u", "d"] {
        for role in ["any", "user:alice", "user:bob"] {
            owned.push(format!("{prefix}perm:{tenant}{collection}:{letter}:{role}"));
        }
    }
    let present = snapshot(probe, &prefix).await;
    owned.into_iter().filter(|k| present.contains_key(k)).collect()
}

/// The bytes of a key and its content (`bytes()`).
async fn bytes(probe: &Probe, key: &str) -> i64 {
    let content = snapshot(probe, key).await.remove(key);
    key.len() as i64
        + match content {
            Some(Content::String(s)) => s.len() as i64,
            Some(Content::Set(members)) => members.iter().map(|m| m.len() as i64).sum(),
            Some(Content::Hash(pairs)) => pairs.iter().map(|(f, v)| (f.len() + v.len()) as i64).sum(),
            _ => 0,
        }
}

/// `bytesOf()`: the bytes of the collection's keys but its grant set and
/// sequence.
async fn bytes_of(probe: &Probe, ns: &str, shared_tables: bool, collection: &str) -> i64 {
    let mut total = 0;
    for key in keys_of(probe, ns, shared_tables, collection).await {
        if key.contains(":grants:") || key.contains(":seq:") {
            continue;
        }
        total += bytes(probe, &key).await;
    }
    total
}

/// Deletes the keys `pattern` matches.
async fn forget(probe: &Probe, pattern: &str) {
    let keys: Vec<String> = raw(probe, redis::cmd("KEYS").arg(pattern)).await;
    for key in keys {
        let _: i64 = raw(probe, redis::cmd("DEL").arg(key)).await;
    }
}

#[utopia_async::test]
async fn test_dropping_a_collection_named_like_a_key_segment_keeps_other_grants() {
    let probe = probe_or_skip!();
    for shared_tables in [false, true] {
        let (adapter, ns) = notes_database(&probe, shared_tables).await;
        let tenant = shared_tables.then_some(TENANT);
        adapter.create_collection(KEY_SEGMENT, &[Attribute::string("title", 64)], &[]).await.unwrap();
        let mut dropped = readers(NOTE, &[], "dropped", tenant);
        dropped.set("$permissions", utopia_database::value::list([redis_probe::s("read(\"any\")")])).unwrap();
        adapter.create_document(&collection(KEY_SEGMENT), dropped).await.unwrap();

        adapter.delete_collection(KEY_SEGMENT).await.unwrap();
        let mut update = readers(NOTE, &["alice"], "kept", tenant);
        update.remove("$id");
        adapter.update_document(&collection(NOTES), NOTE, update, false).await.unwrap();

        assert_eq!(readable_by(&adapter, "alice").await, [NOTE]);
        assert!(
            readable_by(&adapter, "bob").await.is_empty(),
            "Dropping another collection must leave the grants a later revoke removes"
        );
        assert!(
            keys_of(&probe, &ns, shared_tables, KEY_SEGMENT).await.is_empty(),
            "Dropping a collection must remove every key it owns"
        );
    }
}

#[utopia_async::test]
async fn test_dropping_a_collection_removes_grants_written_before_the_registry() {
    let probe = probe_or_skip!();
    for shared_tables in [false, true] {
        let (adapter, ns) = notes_database(&probe, shared_tables).await;
        forget(&probe, &format!("utopia:{ns}:*:grants:*")).await;

        adapter.delete_collection(NOTES).await.unwrap();

        assert!(
            keys_of(&probe, &ns, shared_tables, NOTES).await.is_empty(),
            "Dropping a collection must remove the grants written before the registry existed"
        );
    }
}

#[utopia_async::test]
async fn test_dropping_a_collection_removes_registered_grants_its_id_index_misses() {
    let probe = probe_or_skip!();
    for shared_tables in [false, true] {
        let (adapter, ns) = notes_database(&probe, shared_tables).await;
        forget(&probe, &format!("utopia:{ns}:*:idx:*{NOTES}")).await;

        adapter.delete_collection(NOTES).await.unwrap();

        let grants: Vec<String> =
            keys_of(&probe, &ns, shared_tables, NOTES).await.into_iter().filter(|k| k.contains(":perm:")).collect();
        assert!(
            grants.is_empty(),
            "Dropping a collection must remove the grants it registered, even those its id index no longer lists: {grants:?}"
        );
    }
}

#[utopia_async::test]
async fn test_sizing_a_collection_named_like_a_key_segment_counts_only_its_own_keys() {
    let probe = probe_or_skip!();
    probe.recorder.no_memory.store(true, Ordering::SeqCst);
    for shared_tables in [false, true] {
        let (adapter, ns) = notes_database(&probe, shared_tables).await;
        adapter.create_collection(KEY_SEGMENT, &[Attribute::string("title", 64)], &[]).await.unwrap();
        let mut sized = readers(NOTE, &[], "sized", shared_tables.then_some(TENANT));
        sized.set("$permissions", utopia_database::value::list([redis_probe::s("read(\"any\")")])).unwrap();
        adapter.create_document(&collection(KEY_SEGMENT), sized).await.unwrap();

        assert_eq!(
            adapter.size_of_collection(KEY_SEGMENT).await.unwrap(),
            bytes_of(&probe, &ns, shared_tables, KEY_SEGMENT).await,
            "A collection named like a key segment must not count other collections' grants"
        );
        assert_eq!(adapter.size_of_collection(NOTES).await.unwrap(), bytes_of(&probe, &ns, shared_tables, NOTES).await);
    }
}

#[utopia_async::test]
async fn test_sizing_counts_grants_written_before_the_registry() {
    let probe = probe_or_skip!();
    probe.recorder.no_memory.store(true, Ordering::SeqCst);
    for shared_tables in [false, true] {
        let (adapter, ns) = notes_database(&probe, shared_tables).await;
        forget(&probe, &format!("utopia:{ns}:*:grants:*")).await;

        assert_eq!(
            adapter.size_of_collection(NOTES).await.unwrap(),
            bytes_of(&probe, &ns, shared_tables, NOTES).await,
            "Sizing must count the grants written before the registry existed"
        );
    }
}

#[utopia_async::test]
async fn test_sizing_counts_registered_grants_its_id_index_misses() {
    let probe = probe_or_skip!();
    probe.recorder.no_memory.store(true, Ordering::SeqCst);
    for shared_tables in [false, true] {
        let (adapter, ns) = notes_database(&probe, shared_tables).await;
        forget(&probe, &format!("utopia:{ns}:*:idx:*{NOTES}")).await;
        let unindexed: Vec<String> =
            raw(&probe, redis::cmd("KEYS").arg(format!("utopia:{ns}:redis_unique:doc:*{NOTES}:{NOTE}"))).await;
        assert_eq!(unindexed.len(), 1);
        let expected = bytes_of(&probe, &ns, shared_tables, NOTES).await - bytes(&probe, &unindexed[0]).await;

        assert_eq!(
            adapter.size_of_collection(NOTES).await.unwrap(),
            expected,
            "Sizing must count the grants the collection registered, even those its id index no longer lists"
        );
    }
}

#[utopia_async::test]
async fn test_sizing_under_shared_tables_counts_only_the_selected_tenants_grants() {
    let probe = probe_or_skip!();
    probe.recorder.no_memory.store(true, Ordering::SeqCst);
    let (adapter, ns) = notes_database(&probe, true).await;
    let expected = bytes_of(&probe, &ns, true, NOTES).await;

    adapter.set_tenant(Value::Int(OTHER_TENANT));
    adapter
        .create_document(&collection(NOTES), readers(NOTE, &["carol"], "other tenant", Some(OTHER_TENANT)))
        .await
        .unwrap();
    adapter.set_tenant(Value::Int(TENANT));

    let other: Vec<String> =
        raw(&probe, redis::cmd("KEYS").arg(format!("utopia:{ns}:*:perm:t:{OTHER_TENANT}:{NOTES}:*"))).await;
    assert!(!other.is_empty());
    assert_eq!(
        adapter.size_of_collection(NOTES).await.unwrap(),
        expected,
        "Sizing must count only the selected tenant's grants"
    );
}
