//! On MariaDB and MySQL a transaction reads from the snapshot its first read
//! fixed. A link to a document created after that snapshot, by another
//! connection, is stored on the parent's locked row but cannot be read back
//! through the snapshot, so an upsert leaving the relationship out keeps the
//! stored key rather than the related document the snapshot fails to find.
//!
//! PHP: `tests/e2e/Adapter/Scopes/RelationshipTests.php`
//! (`testAnUpsertInATransactionKeepsALinkCommittedAfterTheTransactionsSnapshot`),
//! with the second connections of `MariaDBTest` and `MySQLTest`.
//!
//! Needs the compat MariaDB (16306) and MySQL (16307); skips one that is not up.

#![cfg(all(feature = "mariadb", feature = "mysql"))]

use std::sync::Arc;

use utopia_database::adapter::Find;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::{BATCH_SIZE, Hook};
use utopia_database::hook::Permissions;
use utopia_database::hook::relationships::Relationships;
use utopia_database::value::{ArrayKey, as_document, to_text};
use utopia_database::{
    Array, Attribute, Authorization, Collection, Database, Document, Permission, Relationship, Role, Value,
};

const DATABASE: &str = "utopiaSnapshotTests";

fn document(pairs: Vec<(&str, Value)>) -> Document {
    let mut array = Array::new();
    for (key, value) in pairs {
        array.set(ArrayKey::from(key), value);
    }
    Document::new(array).unwrap()
}

async fn connect(engine: Engine) -> Option<Sql> {
    let port = if engine == Engine::MariaDb { 16306 } else { 16307 };
    match Sql::connect(engine, Config::mysql("localhost", port).user("root").password("password")).await {
        Ok(adapter) => Some(adapter),
        Err(error) => {
            eprintln!("skipping {engine:?}: {}", error.message());
            None
        }
    }
}

/// A database on its own connection, with the hooks of the PHP e2e suite.
fn database(adapter: Sql, authorization: &Arc<Authorization>, namespace: &str) -> Database {
    let database =
        Database::new(Arc::new(adapter), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    database.set_authorization(authorization.clone());
    database.set_database(DATABASE).set_namespace(namespace);
    database.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    database.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    database
}

async fn an_upsert_in_a_transaction_keeps_a_link_committed_after_the_transactions_snapshot(engine: Engine) {
    let Some(main) = connect(engine).await else { return };
    let Some(second) = connect(engine).await else { return };
    let authorization = Arc::new(Authorization::new(true));
    authorization.add_role("any");
    let namespace = format!("myapp_{}", utopia_database::id::unique().unwrap());
    let other = database(second, &authorization, &namespace);
    let database = database(main, &authorization, &namespace);
    if database.exists(None).await.unwrap() {
        database.delete(None).await.unwrap();
    }
    database.create(None).await.unwrap();

    let permissions =
        vec![Permission::create(&Role::any()), Permission::read(&Role::any()), Permission::update(&Role::any())];
    for id in ["snapshotTargets", "snapshotParents"] {
        database
            .create_collection(
                Collection::create(
                    id,
                    "",
                    vec![Attribute::string("name", 32)],
                    vec![],
                    Some(permissions.clone()),
                    true,
                    Array::new(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
    }
    database
        .create_relationship("snapshotParents", Relationship::many_to_one("snapshotTargets").key("target"))
        .await
        .unwrap();
    database
        .create_document(
            "snapshotParents",
            document(vec![("$id", Value::from("parent")), ("name", Value::from("parent"))]),
        )
        .await
        .unwrap();

    let targets = database.get_collection("snapshotTargets").await.unwrap();
    database
        .with_transaction(|| async {
            database.adapter().find(&targets, Vec::new(), Find { limit: Some(1), ..Find::default() }).await?;

            other
                .create_document(
                    "snapshotTargets",
                    document(vec![("$id", Value::from("target")), ("name", Value::from("target"))]),
                )
                .await?;
            other
                .update_document("snapshotParents", "parent", document(vec![("target", Value::from("target"))]))
                .await?;

            database
                .upsert_documents(
                    "snapshotParents",
                    vec![document(vec![("$id", Value::from("parent")), ("name", Value::from("renamed"))])],
                    BATCH_SIZE,
                    None,
                    None,
                )
                .await?;
            Ok(())
        })
        .await
        .unwrap();

    let parent = database.get_document("snapshotParents", "parent", Vec::new(), false).await.unwrap();
    assert_eq!(parent.get("name").map(to_text).as_deref(), Some("renamed"), "{engine:?}");
    let target = parent
        .get("target")
        .and_then(as_document)
        .unwrap_or_else(|| panic!("{engine:?}: the upsert keeps the link the other connection committed"));
    assert_eq!(target.id(), "target", "{engine:?}");
}

#[utopia_async::test]
async fn mariadb() {
    an_upsert_in_a_transaction_keeps_a_link_committed_after_the_transactions_snapshot(Engine::MariaDb).await;
}

#[utopia_async::test]
async fn mysql() {
    an_upsert_in_a_transaction_keeps_a_link_committed_after_the_transactions_snapshot(Engine::MySql).await;
}
