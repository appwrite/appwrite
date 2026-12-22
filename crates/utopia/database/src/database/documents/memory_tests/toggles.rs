//! PHP: `TogglesTest` (the cases that need an engine), the write cases of
//! `ScopedToggleCoroutineTest` (coroutines are futures joined in one task
//! here), and `Documents/SkipDuplicatesPermissionTest`'s Memory case.

use std::sync::Arc;

use utopia_async::sync::oneshot;

use super::s;
use crate::adapter::memory::Memory;
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::testing::{Call, block_on};
use crate::database::testing_intercepted::Intercepted;
use crate::database::testing_memory::{collection, doc, memory};
use crate::database::{Database, METADATA};
use crate::document::Document;
use crate::error::{Kind, Result};
use crate::filter::Callback;
use crate::index::Index;
use crate::permission::{Permission, PermissionType};
use crate::query::Query;
use crate::role::Role;
use crate::validator::authorization::Authorization;
use crate::value::{Array, Value, list};

const NOTES: &str = "notes";
const SHOUT: &str = "shout";
const PAST: &str = "2000-01-01T00:00:00.000+00:00";

fn shout() -> Arc<dyn crate::filter::Codec> {
    let map = |f: fn(&str) -> String| {
        move |value: Value| {
            Ok(match &value {
                Value::Str(text) => s(&f(&String::from_utf8_lossy(text.as_bytes()))),
                _ => value,
            })
        }
    };
    Arc::new(Callback::new(SHOUT, map(|t| t.to_lowercase()), map(|t| t.to_uppercase())))
}

async fn seeded() -> Database {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let db = Database::with_filters(Arc::new(Memory::new()), cache, vec![shout()]).unwrap();
    db.set_authorization(Arc::new(Authorization::new(true)));
    db.set_database("toggles").set_namespace(&format!("toggles_{}", crate::id::unique().unwrap()));
    db.create(None).await.unwrap();
    let any = Role::any();
    let attributes = vec![Attribute::string("title", 64).filters([SHOUT])];
    collection(&db, NOTES, attributes, vec![Permission::create(&any), Permission::read(&any)], true).await;
    db.create_document(NOTES, doc(vec![("$id", s("note")), ("title", s("Quiet"))])).await.unwrap();
    db
}

async fn title(db: &Database) -> Option<Value> {
    db.get_document(NOTES, "note", Vec::new(), false).await.unwrap().get("title").cloned()
}

#[test]
fn filtering_off_reads_the_stored_value() {
    block_on(async {
        let db = seeded().await;
        let none: Option<&[&str]> = None;
        assert_eq!(title(&db).await, Some(s("QUIET")));
        assert_eq!(Box::pin(db.with_filtering(false, none, title(&db))).await, Some(s("quiet")));
        db.set_filtering(false);
        assert_eq!(title(&db).await, Some(s("quiet")));
        assert_eq!(Box::pin(db.with_filtering(true, none, title(&db))).await, Some(s("QUIET")));
    });
}

#[test]
fn named_filters_are_turned_off_and_back_on() {
    block_on(async {
        let db = seeded().await;
        let named = Some(&[SHOUT][..]);
        assert_eq!(Box::pin(db.with_filtering(false, named, title(&db))).await, Some(s("quiet")));
        assert!(db.with_filtering(false, named, async { db.is_filtering() }).await);
        let back_on = db.with_filtering(true, named, title(&db));
        assert_eq!(Box::pin(db.skip_filters(named, back_on)).await, Some(s("QUIET")));
    });
}

fn dated(id: &str) -> Document {
    doc(vec![("$id", s(id)), ("$createdAt", s(PAST)), ("title", s(id))])
}

#[test]
fn preserved_dates_keep_the_given_creation_time() {
    block_on(async {
        let db = seeded().await;
        let preserved = Box::pin(db.with_preserve_dates(true, db.create_document(NOTES, dated("preserved")))).await;
        let stamped = Box::pin(db.with_preserve_dates(false, db.create_document(NOTES, dated("stamped")))).await;
        assert_eq!(preserved.unwrap().created_at(), Some(PAST));
        assert_ne!(stamped.unwrap().created_at(), Some(PAST));
    });
}

#[test]
fn ignore_duplicates_skips_an_existing_id_only_inside_its_future() {
    block_on(async {
        let db = seeded().await;
        let duplicate =
            || db.create_documents(NOTES, vec![doc(vec![("$id", s("note")), ("title", s("again"))])], 1000, None);
        assert_eq!(Box::pin(db.ignore_duplicates(duplicate())).await.unwrap(), 0);
        assert_eq!(title(&db).await, Some(s("QUIET")));
        assert!(duplicate().await.unwrap_err().is_a(Kind::Duplicate));
    });
}

// ---- ScopedToggleCoroutineTest --------------------------------------------

async fn shared_notes() -> Database {
    let db = memory("scoped").await;
    db.set_shared_tables(true).set_tenant(Value::Int(1));
    let any = Role::any();
    let permissions = vec![Permission::create(&any), Permission::read(&any), Permission::update(&any)];
    for tenant in [1, 2, 3] {
        let create = collection(&db, NOTES, vec![Attribute::string("title", 64)], permissions.clone(), true);
        Box::pin(db.with_tenant(Value::Int(tenant), create)).await;
    }
    db
}

async fn ids_under(db: &Database, tenant: i64) -> Vec<String> {
    let found = Box::pin(db.with_tenant(Value::Int(tenant), db.find(NOTES, Vec::new(), PermissionType::Read))).await;
    found.unwrap().iter().map(|d| d.id().to_owned()).collect()
}

#[test]
fn a_sibling_writes_under_its_own_tenant_while_another_is_inside_with_tenant() {
    block_on(async {
        let db = shared_notes().await;
        let (entered_tx, entered_rx) = oneshot::channel::<()>();
        let (written_tx, written_rx) = oneshot::channel::<()>();
        let note = |id: &str| doc(vec![("$id", s(id)), ("title", s(id))]);
        let scoped = db.with_tenant(Value::Int(2), async {
            let _ = entered_tx.send(());
            let _ = written_rx.await;
            db.create_document(NOTES, note("scoped")).await.map(drop)
        });
        let sibling = async {
            let _ = entered_rx.await;
            let sibling = db.create_document(NOTES, note("sibling")).await.map(drop);
            let own = db.with_tenant(Value::Int(3), db.create_document(NOTES, note("own"))).await.map(drop);
            let _ = written_tx.send(());
            (sibling, own)
        };
        let (scoped, (sibling, own)) = futures_util::join!(Box::pin(scoped), Box::pin(sibling));
        scoped.unwrap();
        sibling.unwrap();
        own.unwrap();
        assert_eq!(db.tenant(), Value::Int(1));
        assert_eq!(ids_under(&db, 1).await, ["sibling"]);
        assert_eq!(ids_under(&db, 2).await, ["scoped"]);
        assert_eq!(ids_under(&db, 3).await, ["own"]);
    });
}

#[test]
fn a_siblings_dates_are_not_preserved_while_another_is_inside_with_preserve_dates() {
    block_on(async {
        let db = memory("scoped").await;
        let any = Role::any();
        let permissions = vec![Permission::create(&any), Permission::read(&any)];
        collection(&db, NOTES, vec![Attribute::string("title", 64)], permissions, true).await;
        let (entered_tx, entered_rx) = oneshot::channel::<()>();
        let (written_tx, written_rx) = oneshot::channel::<()>();
        let inside = db.with_preserve_dates(true, async {
            let _ = entered_tx.send(());
            let _ = written_rx.await;
            db.create_document(NOTES, dated("preserved")).await.map(drop)
        });
        let sibling = async {
            let _ = entered_rx.await;
            let stamped = db.create_document(NOTES, dated("stamped")).await.map(drop);
            let _ = written_tx.send(());
            stamped
        };
        let (inside, sibling) = futures_util::join!(Box::pin(inside), Box::pin(sibling));
        inside.unwrap();
        sibling.unwrap();
        let db = &db;
        let created = |id: &'static str| async move {
            db.get_document(NOTES, id, Vec::new(), false).await.unwrap().created_at().map(str::to_owned)
        };
        assert_eq!(created("preserved").await.as_deref(), Some(PAST));
        assert_ne!(created("stamped").await.as_deref(), Some(PAST));
    });
}

#[test]
fn a_sibling_is_rejected_while_another_is_inside_ignore_duplicates() {
    block_on(async {
        let db = seeded().await;
        let (entered_tx, entered_rx) = oneshot::channel::<()>();
        let (released_tx, released_rx) = oneshot::channel::<()>();
        let duplicate =
            || db.create_documents(NOTES, vec![doc(vec![("$id", s("note")), ("title", s("again"))])], 1000, None);
        let inside = db.ignore_duplicates(async {
            let _ = entered_tx.send(());
            let _ = released_rx.await;
            duplicate().await
        });
        let sibling = async {
            let _ = entered_rx.await;
            let outcome = duplicate().await;
            let _ = released_tx.send(());
            outcome
        };
        let (inside, sibling) = futures_util::join!(Box::pin(inside), Box::pin(sibling));
        assert_eq!(inside.unwrap(), 0, "skipped inside");
        assert!(sibling.unwrap_err().is_a(Kind::Duplicate), "rejected in the sibling");
    });
}

// ---- SkipDuplicatesPermissionTest (Memory) --------------------------------

#[test]
fn the_memory_adapter_counts_only_inserted_documents() {
    block_on(async {
        let authorization = Arc::new(Authorization::new(true));
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
        let db = Database::new(Arc::new(Memory::new()), cache);
        db.set_authorization(authorization.clone());
        db.set_database("skip_duplicates_permission").set_namespace("skip_duplicates_permission");
        db.create(None).await.unwrap();
        let definition = Collection::create(
            NOTES,
            NOTES,
            vec![Attribute::integer("rank"), Attribute::string("slug", 64)],
            vec![Index::unique("slug", ["slug"], Vec::new(), Vec::new()).unwrap()],
            Some(vec![Permission::create(&Role::any())]),
            true,
            Array::new(),
        )
        .unwrap();
        db.create_collection(definition).await.unwrap();
        let note = |id: &str, reader: &Role, rank: i64, slug: Option<&str>| {
            doc(vec![
                ("$id", s(id)),
                ("$permissions", list([s(&Permission::read(reader))])),
                ("rank", Value::Int(rank)),
                ("slug", s(slug.unwrap_or(id))),
            ])
        };
        let alice = Role::user("alice", "");
        db.create_document(NOTES, note("existing", &alice, 5, None)).await.unwrap();
        let mut emitted = Vec::new();
        let mut on_next = |(document, _): (Document, Option<Document>)| {
            emitted.push(document.id().to_owned());
            Ok(())
        };
        let any = Role::any();
        let batch = vec![
            note("existing", &any, 7, None),
            note("other", &any, 4, Some("existing")),
            note("fresh", &any, 3, None),
            note("fresh", &any, 2, None),
        ];
        let created: Result<i64> =
            Box::pin(db.ignore_duplicates(db.create_documents(NOTES, batch, 1000, Some(&mut on_next)))).await;
        let readable = db.find(NOTES, vec![Query::order_asc("$id", None)], PermissionType::Read).await.unwrap();
        let readable: Vec<&str> = readable.iter().map(Document::id).collect();
        assert_eq!(readable, ["fresh"]);
        assert_eq!(created.unwrap(), 1);
        assert_eq!(emitted, ["fresh"]);
    });
}

async fn cached_notes(attributes: Vec<Attribute>) -> Database {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
    let db = Database::with_filters(Arc::new(Memory::new()), cache, vec![shout()]).unwrap();
    db.set_authorization(Arc::new(Authorization::new(true)));
    db.set_database("toggles").set_namespace(&format!("toggles_{}", crate::id::unique().unwrap()));
    db.create(None).await.unwrap();
    let any = Role::any();
    collection(&db, NOTES, attributes, vec![Permission::create(&any), Permission::read(&any)], true).await;
    db.create_document(NOTES, doc(vec![("$id", s("note")), ("title", s("Quiet"))])).await.unwrap();
    db.purge_cached_document(NOTES, "note").await.unwrap();
    db
}

/// A read skipping a filter that transforms a stored value keeps a cache
/// field of its own: cached or not, it reads the stored value.
#[test]
fn a_read_skipping_a_transforming_filter_keeps_its_own_cache_field() {
    block_on(async {
        let db = cached_notes(vec![Attribute::string("title", 64).filters([SHOUT])]).await;
        let skipped = Some(&[SHOUT][..]);
        assert_eq!(Box::pin(db.skip_filters(skipped, title(&db))).await, Some(s("quiet")));
        assert_eq!(title(&db).await, Some(s("QUIET")));
        assert_eq!(Box::pin(db.skip_filters(skipped, title(&db))).await, Some(s("quiet")));
        assert_eq!(title(&db).await, Some(s("QUIET")));
    });
}

const FILL: &str = "fillFromElsewhere";

/// A filter whose decode only fills its attribute.
struct Fill;

#[async_trait::async_trait]
impl crate::database::filters::Filter for Fill {
    async fn encode(&self, _: Value, _: &Document, _: &Database, _attribute: &str, _collection: &str) -> Result<Value> {
        Ok(Value::Null)
    }
    async fn decode(&self, _: Value, _: &Document, _: &Database, _: &str, _collection: &str) -> Result<Value> {
        Ok(s("filled"))
    }
    fn signature(&self) -> String {
        "fill:fill".to_owned()
    }
    fn populates(&self) -> bool {
        true
    }
}

async fn extra(db: &Database) -> Option<Value> {
    db.get_document(NOTES, "note", Vec::new(), false).await.unwrap().get("extra").cloned()
}

/// A read skipping only a populating filter shares the full read's cache
/// field: it is served what a full read cached, and never fills the field
/// with a document its skipped filter left out.
#[test]
fn a_read_skipping_a_populating_filter_never_fills_the_shared_field() {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter(FILL, Arc::new(Fill));
    let _restore = crate::database::Finally::new(|| crate::database::filters::remove_global_filter(FILL));
    block_on(async {
        let db = cached_notes(vec![
            Attribute::string("title", 64).filters([SHOUT]),
            Attribute::string("extra", 64).filters([FILL]),
        ])
        .await;
        let skipped = Some(&[FILL][..]);
        assert_ne!(Box::pin(db.skip_filters(skipped, extra(&db))).await, Some(s("filled")));
        assert_eq!(extra(&db).await, Some(s("filled")), "the skipping read filled the shared field");
        assert_eq!(Box::pin(db.skip_filters(skipped, extra(&db))).await, Some(s("filled")));
    });
}

/// The `getDocument()` calls on `collection`.
fn reads(adapter: &Intercepted, collection: &str) -> usize {
    adapter
        .calls_of("getDocument")
        .iter()
        .filter(|c| matches!(c, Call::GetDocument { collection: read, .. } if read.id() == collection))
        .count()
}

/// A read skipping a populating filter fills the collection's definition,
/// which a later read is served whether it skips the filter or not, and
/// still fills no document.
#[test]
fn a_read_skipping_a_populating_filter_fills_the_definition_and_no_document() {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter(FILL, Arc::new(Fill));
    let _restore = crate::database::Finally::new(|| crate::database::filters::remove_global_filter(FILL));
    block_on(async {
        let adapter = Intercepted::new();
        let namespace = format!("toggles_{}", crate::id::unique().unwrap());
        let over = |cache: Arc<dyn utopia_cache::DynAdapter>| {
            let db = Database::new(adapter.clone(), Arc::new(utopia_cache::Cache::from_dyn(cache)));
            db.set_authorization(Arc::new(Authorization::new(true)));
            db.set_database("toggles").set_namespace(&namespace);
            db
        };
        let seeding = over(Arc::new(utopia_cache::None));
        seeding.create(None).await.unwrap();
        let any = Role::any();
        let attributes = vec![Attribute::string("extra", 64).filters([FILL])];
        collection(&seeding, NOTES, attributes, vec![Permission::create(&any), Permission::read(&any)], true).await;
        seeding.create_document(NOTES, doc(vec![("$id", s("note"))])).await.unwrap();

        let db = over(Arc::new(utopia_cache::Memory::new()));
        let skipped = Some(&[FILL][..]);
        adapter.clear_calls();
        assert_ne!(Box::pin(db.skip_filters(skipped, extra(&db))).await, Some(s("filled")));
        assert_eq!((reads(&adapter, METADATA), reads(&adapter, NOTES)), (1, 1));

        adapter.clear_calls();
        assert_ne!(Box::pin(db.skip_filters(skipped, extra(&db))).await, Some(s("filled")));
        assert_eq!((reads(&adapter, METADATA), reads(&adapter, NOTES)), (0, 1));

        adapter.clear_calls();
        assert_eq!(extra(&db).await, Some(s("filled")));
        assert_eq!((reads(&adapter, METADATA), reads(&adapter, NOTES)), (0, 1));
    });
}

#[test]
fn sparse_update_with_filtering_off_preserves_unregistered_filtered_attribute() {
    block_on(async {
        let adapter = Arc::new(Memory::new());
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
        let namespace = format!("toggles_{}", crate::id::unique().unwrap());
        let any = Role::any();
        let permissions = vec![Permission::create(&any), Permission::read(&any), Permission::update(&any)];

        // Seed the row with an attribute whose filter ("cipher") is registered on the writer.
        let cipher = Arc::new(Callback::new(
            "cipher",
            |v: Value| Ok(s(&format!("enc:{}", crate::value::to_text(&v)))),
            |v: Value| {
                let text = crate::value::to_text(&v);
                Ok(s(text.strip_prefix("enc:").unwrap_or(&text)))
            },
        ));
        let writer = Database::with_filters(adapter.clone(), cache.clone(), vec![cipher]).unwrap();
        writer.set_authorization(Arc::new(Authorization::new(true)));
        writer.set_database("toggles").set_namespace(&namespace);
        writer.create(None).await.unwrap();
        let attributes =
            vec![Attribute::string("title", 64), Attribute::string("secret", 256).filters(["json", "cipher"])];
        collection(&writer, NOTES, attributes, permissions, true).await;
        writer
            .create_document(
                NOTES,
                doc(vec![
                    ("$id", s("n1")),
                    ("title", s("before")),
                    ("secret", Value::Array([("k".into(), s("v"))].into_iter().collect())),
                ]),
            )
            .await
            .unwrap();
        let stored_secret =
            Box::pin(writer.skip_filters::<_, &str>(None, writer.get_document(NOTES, "n1", Vec::new(), false)))
                .await
                .unwrap()
                .raw("secret")
                .cloned()
                .unwrap();

        // A second handle without "cipher" registered and with filtering disabled can sparsely
        // update "title" while keeping "secret" byte-for-byte identical, and still fails closed
        // if it tries to write "secret".
        let reader = Database::new(adapter, cache);
        reader.set_authorization(Arc::new(Authorization::new(false)));
        reader.set_database("toggles").set_namespace(&namespace);
        reader.set_filtering(false);

        let mut sparse = Document::empty();
        sparse.put("title", s("after"));
        reader.update_document(NOTES, "n1", sparse).await.unwrap();

        let reloaded = writer.get_document(NOTES, "n1", Vec::new(), false).await.unwrap();
        assert_eq!(reloaded.get("title"), Some(&s("after")));
        let after_stored =
            Box::pin(writer.skip_filters::<_, &str>(None, writer.get_document(NOTES, "n1", Vec::new(), false)))
                .await
                .unwrap()
                .raw("secret")
                .cloned()
                .unwrap();
        assert_eq!(after_stored, stored_secret);

        let mut bad = Document::empty();
        bad.put("secret", s("plaintext"));
        let err = reader.update_document(NOTES, "n1", bad).await.unwrap_err();
        assert!(err.is_a(Kind::NotFound), "expected NotFound for unregistered filter, got {err:?}");

        // Partial exclusion (`skip_filters(["json"])` while "cipher" still decodes) must restore
        // the exact stored ciphertext rather than persisting decrypted plaintext JSON.
        let mut partial = Document::empty();
        partial.put("title", s("partial"));
        let only_json = Some(&["json"][..]);
        Box::pin(writer.skip_filters(only_json, writer.update_document(NOTES, "n1", partial))).await.unwrap();
        let after_partial =
            Box::pin(writer.skip_filters::<_, &str>(None, writer.get_document(NOTES, "n1", Vec::new(), false)))
                .await
                .unwrap()
                .raw("secret")
                .cloned()
                .unwrap();
        assert_eq!(after_partial, stored_secret);
        let decoded_after_partial = writer.get_document(NOTES, "n1", Vec::new(), false).await.unwrap();
        assert_eq!(decoded_after_partial.get("title"), Some(&s("partial")));
        assert_eq!(
            decoded_after_partial.get("secret"),
            Some(&Value::Array([("k".into(), s("v"))].into_iter().collect()))
        );
    });
}

#[test]
fn cursor_pagination_with_filtering_off_and_exclusions_skips_disabled_filters() {
    block_on(async {
        let adapter = Arc::new(Memory::new());
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
        let namespace = format!("toggles_{}", crate::id::unique().unwrap());
        let any = Role::any();
        let permissions = vec![Permission::create(&any), Permission::read(&any)];

        let cipher = Arc::new(Callback::new(
            "cipher",
            |v: Value| Ok(s(&format!("enc:{}", crate::value::to_text(&v)))),
            |v: Value| {
                let text = crate::value::to_text(&v);
                Ok(s(text.strip_prefix("enc:").unwrap_or(&text)))
            },
        ));
        let writer = Database::with_filters(adapter.clone(), cache.clone(), vec![cipher]).unwrap();
        writer.set_authorization(Arc::new(Authorization::new(true)));
        writer.set_database("toggles").set_namespace(&namespace);
        writer.create(None).await.unwrap();
        let attributes =
            vec![Attribute::string("title", 64), Attribute::string("secret", 256).filters(["json", "cipher"])];
        collection(&writer, NOTES, attributes, permissions, true).await;
        for (id, title) in [("n1", "first"), ("n2", "second"), ("n3", "third")] {
            writer
                .create_document(
                    NOTES,
                    doc(vec![
                        ("$id", s(id)),
                        ("title", s(title)),
                        ("secret", Value::Array([("k".into(), s(title))].into_iter().collect())),
                    ]),
                )
                .await
                .unwrap();
        }

        // Handle without "cipher" registered and filtering off: multi-page cursor_after pagination
        // must not try to encode the cursor's undecoded filtered attributes.
        let reader = Database::new(adapter, cache);
        reader.set_authorization(Arc::new(Authorization::new(false)));
        reader.set_database("toggles").set_namespace(&namespace);
        reader.set_filtering(false);

        let page1 = reader
            .find(NOTES, vec![Query::order_asc("$sequence", None), Query::limit(2)], PermissionType::Read)
            .await
            .unwrap();
        assert_eq!(page1.iter().map(Document::id).collect::<Vec<_>>(), vec!["n1", "n2"]);
        let page2 = reader
            .find(
                NOTES,
                vec![Query::order_asc("$sequence", None), Query::limit(2), Query::cursor_after(page1.last().unwrap())],
                PermissionType::Read,
            )
            .await
            .unwrap();
        assert_eq!(page2.iter().map(Document::id).collect::<Vec<_>>(), vec!["n3"]);

        // Handle without "cipher" registered, filtering on, but "cipher" excluded via skip_filters:
        // cursor pagination must skip the excluded filter as well.
        reader.set_filtering(true);
        let skip_cipher = Some(&["cipher"][..]);
        let page1_ex = Box::pin(reader.skip_filters(
            skip_cipher,
            reader.find(NOTES, vec![Query::order_asc("$sequence", None), Query::limit(2)], PermissionType::Read),
        ))
        .await
        .unwrap();
        let page2_ex = Box::pin(reader.skip_filters(
            skip_cipher,
            reader.find(
                NOTES,
                vec![
                    Query::order_asc("$sequence", None),
                    Query::limit(2),
                    Query::cursor_after(page1_ex.last().unwrap()),
                ],
                PermissionType::Read,
            ),
        ))
        .await
        .unwrap();
        assert_eq!(page2_ex.iter().map(Document::id).collect::<Vec<_>>(), vec!["n3"]);

        // Partial filter exclusion on the writer handle ("json" skipped, "cipher" active) when
        // ordering by the filtered attribute itself: `encode_cursor` re-runs only the active
        // "cipher" filter so the cursor matches the stored value.
        let only_json = Some(&["json"][..]);
        let page1_part = Box::pin(writer.skip_filters(
            only_json,
            writer.find(NOTES, vec![Query::order_asc("secret", None), Query::limit(2)], PermissionType::Read),
        ))
        .await
        .unwrap();
        assert_eq!(page1_part.iter().map(Document::id).collect::<Vec<_>>(), vec!["n1", "n2"]);
        let page2_part = Box::pin(writer.skip_filters(
            only_json,
            writer.find(
                NOTES,
                vec![
                    Query::order_asc("secret", None),
                    Query::limit(2),
                    Query::cursor_after(page1_part.last().unwrap()),
                ],
                PermissionType::Read,
            ),
        ))
        .await
        .unwrap();
        assert_eq!(page2_part.iter().map(Document::id).collect::<Vec<_>>(), vec!["n3"]);
    });
}
