//! Memory's index records following a renamed field: `renameAttribute`,
//! `updateAttribute` and a relationship key rename through
//! `renameDocumentField`, and their rollbacks.
//!
//! PHP: `Attributes\RenamePathsTest` (`testARenameKeepsTheUniqueIndexOfADeclaredDottedAttribute`,
//! `testARenameKeepsTheUniqueIndexOfADeclaredDottedAttributeBesideItsHead`,
//! `testARenameLeavesAnIndexOnAnObjectPathThatFiltersTheSame`,
//! `testARolledBackRenameRestoresTheIndexedAttributeAsDeclared`), on the
//! adapter, and `Memory::renameIndexedField`.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::adapter::memory::Memory;
use crate::adapter::memory::store::{self, k};
use crate::adapter::{Adapter, Relationships};
use crate::attribute::Attribute;
use crate::database::testing::block_on;
use crate::index::Index;
use crate::relationship::{Relationship, RelationshipSide, Update};
use crate::value::{Value, to_text};

const DATABASE: &str = "index_rename";

#[derive(Clone, Copy, Debug)]
enum Rename {
    Attribute,
    Update,
}

const RENAMES: [Rename; 2] = [Rename::Attribute, Rename::Update];

async fn adapter() -> Memory {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let adapter = Memory::new();
    adapter.set_database(DATABASE);
    adapter.set_namespace(&format!("index_rename_{}", NEXT.fetch_add(1, Ordering::SeqCst)));
    adapter.create(DATABASE).await.unwrap();
    adapter
}

async fn rename(adapter: &Memory, rename: Rename, collection: &str, old: &str, new: &str) {
    match rename {
        Rename::Attribute => adapter.rename_attribute(collection, old, new).await.unwrap(),
        Rename::Update => adapter.update_attribute(collection, old, &Attribute::string(new, 64)).await.unwrap(),
    };
}

fn unique(key: &str, attribute: &str) -> Index {
    Index::unique(key, [attribute], Vec::new(), Vec::new()).unwrap()
}

/// `$this->data[$key]['indexes'][$index]['attributes']`.
fn indexed_attributes(adapter: &Memory, collection: &str, index: &str) -> Vec<String> {
    let data = adapter.data();
    let path = [k(&adapter.storage_key(collection)), k("indexes"), k(index), k("attributes")];
    match store::get(&data, &path) {
        Some(Value::Array(attributes)) => attributes.values().map(to_text).collect(),
        _ => panic!("index {index} of {collection} has no attributes"),
    }
}

async fn dotted(head: Attribute) -> Memory {
    let adapter = adapter().await;
    adapter
        .create_collection("dotted", &[head, Attribute::string("a.b", 64)], &[unique("unique_ab", "a.b")])
        .await
        .unwrap();
    adapter
}

#[test]
fn a_rename_moves_the_index_of_a_declared_dotted_attribute() {
    block_on(async {
        for how in RENAMES {
            let adapter = adapter().await;
            adapter
                .create_collection("dotted", &[Attribute::string("a.b", 64)], &[unique("unique_ab", "a.b")])
                .await
                .unwrap();
            rename(&adapter, how, "dotted", "a.b", "title").await;
            assert_eq!(indexed_attributes(&adapter, "dotted", "unique_ab"), ["title"], "{how:?}");
        }
    });
}

#[test]
fn a_rename_moves_the_index_of_a_declared_dotted_attribute_beside_a_string_head() {
    block_on(async {
        for how in RENAMES {
            let adapter = dotted(Attribute::string("a", 64)).await;
            rename(&adapter, how, "dotted", "a.b", "title").await;
            assert_eq!(indexed_attributes(&adapter, "dotted", "unique_ab"), ["title"], "{how:?}");
        }
    });
}

#[test]
fn a_rename_moves_the_index_of_a_declared_dotted_attribute_beside_an_object_head() {
    block_on(async {
        for how in RENAMES {
            let adapter = dotted(Attribute::object("a")).await;
            rename(&adapter, how, "dotted", "a.b", "title").await;
            assert_eq!(
                indexed_attributes(&adapter, "dotted", "unique_ab"),
                ["title"],
                "{how:?} matches the declared key exactly, before treating a.b as a path under the object a"
            );
        }
    });
}

#[test]
fn a_rename_leaves_an_index_on_an_object_path_that_filters_the_same() {
    block_on(async {
        for how in RENAMES {
            let adapter = adapter().await;
            let attributes = [Attribute::object("meta"), Attribute::string("metacolour", 64)];
            adapter.create_collection("notes", &attributes, &[unique("unique_colour", "meta.colour")]).await.unwrap();
            rename(&adapter, how, "notes", "metacolour", "tint").await;
            assert_eq!(indexed_attributes(&adapter, "notes", "unique_colour"), ["meta.colour"], "{how:?}");
        }
    });
}

#[test]
fn a_rename_of_an_object_attribute_leaves_the_paths_under_it() {
    block_on(async {
        let adapter = adapter().await;
        adapter
            .create_collection("notes", &[Attribute::object("meta")], &[unique("unique_colour", "meta.colour")])
            .await
            .unwrap();
        adapter.rename_attribute("notes", "meta", "info").await.unwrap();
        assert_eq!(indexed_attributes(&adapter, "notes", "unique_colour"), ["meta.colour"]);
    });
}

#[test]
fn a_rename_moves_an_index_naming_the_attribute_in_another_case() {
    block_on(async {
        let adapter = adapter().await;
        adapter
            .create_collection("items", &[Attribute::string("name", 64)], &[unique("unique_name", "Name")])
            .await
            .unwrap();
        adapter.rename_attribute("items", "name", "title").await.unwrap();
        assert_eq!(indexed_attributes(&adapter, "items", "unique_name"), ["title"]);
    });
}

#[test]
fn a_rolled_back_rename_restores_the_indexed_attribute_as_declared() {
    block_on(async {
        for how in RENAMES {
            let adapter = adapter().await;
            adapter
                .create_collection("dotted", &[Attribute::string("a.b", 64)], &[unique("unique_ab", "a.b")])
                .await
                .unwrap();
            adapter.start_transaction().await.unwrap();
            rename(&adapter, how, "dotted", "a.b", "title").await;
            assert_eq!(indexed_attributes(&adapter, "dotted", "unique_ab"), ["title"], "{how:?}");
            adapter.rollback_transaction().await.unwrap();
            assert_eq!(
                indexed_attributes(&adapter, "dotted", "unique_ab"),
                ["a.b"],
                "{how:?}: the rollback restores the attribute as the index declared it"
            );
        }
    });
}

async fn posts() -> (Memory, Relationship) {
    let adapter = adapter().await;
    adapter.create_collection("authors", &[], &[]).await.unwrap();
    adapter.create_collection("posts", &[], &[unique("unique_author", "author")]).await.unwrap();
    let relationship = Relationship::many_to_one("authors").key("author").two_way_key("posts");
    adapter.create_relationship("posts", &relationship).await.unwrap();
    (adapter, relationship)
}

fn rekey(key: &str) -> Update {
    Update { key: Some(key.to_owned()), ..Update::default() }
}

#[test]
fn a_relationship_rename_moves_its_indexes() {
    block_on(async {
        let (adapter, relationship) = posts().await;
        adapter.update_relationship("posts", &relationship, RelationshipSide::Parent, &rekey("writer")).await.unwrap();
        assert_eq!(indexed_attributes(&adapter, "posts", "unique_author"), ["writer"]);
    });
}

#[test]
fn a_rolled_back_relationship_rename_restores_its_indexes() {
    block_on(async {
        let (adapter, relationship) = posts().await;
        adapter.start_transaction().await.unwrap();
        adapter.update_relationship("posts", &relationship, RelationshipSide::Parent, &rekey("writer")).await.unwrap();
        assert_eq!(indexed_attributes(&adapter, "posts", "unique_author"), ["writer"]);
        adapter.rollback_transaction().await.unwrap();
        assert_eq!(indexed_attributes(&adapter, "posts", "unique_author"), ["author"]);
    });
}
