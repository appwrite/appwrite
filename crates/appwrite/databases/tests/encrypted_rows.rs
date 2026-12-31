//! What a list cached with a `ttl` holds of encrypted values: as they are stored, in the rows
//! listed and in the related rows nested in them, while a hit answers what the miss did.

mod support;

use std::sync::Arc;

use appwrite_databases::encrypted_rows::EncryptedRows;
use support::{
    Hashes, Stack, column, document, relationship, remove_databases, set_encryption_key, stack_with_cache, strings,
};
use utopia_cache::Adapter;
use utopia_database::relationship::Relationship;
use utopia_database::value::Array;
use utopia_database::{Attribute, PermissionType, Query, Value};

const VAULTS: &str = "/v1/databases/legacy/collections/vaults/documents";

/// `attribute`, encrypted.
fn encrypted(mut attribute: Attribute) -> Attribute {
    attribute.filters = vec!["encrypt".to_owned()];
    attribute
}

/// `vaults`, each with an encrypted value and list and its `keeper`, whose `pin` is encrypted: two
/// vaults share a keeper, one has none and no encrypted value. Returns the vaults' table.
async fn vaults(stack: &Stack) -> String {
    let (db, legacy) = (&stack.seeded.db, &stack.seeded.legacy);
    let any = ["read(\"any\")"];
    let columns = vec![
        column(Attribute::string("name", 128), "string"),
        column(encrypted(Attribute::string("pin", 1024)), "string"),
        relationship("vaults", "vaults", "manyToOne", "keeper", "child"),
    ];
    let keepers = support::collection_of(db, legacy, "legacy", "keepers", &any, false, true, columns).await;
    let columns = vec![
        column(Attribute::string("title", 128), "string"),
        column(encrypted(Attribute::string("secret", 1024)), "string"),
        column(encrypted(Attribute::string("codes", 1024)).array(true), "string"),
        relationship("keeper", "keepers", "manyToOne", "vaults", "parent"),
    ];
    let vaults = support::collection_of(db, legacy, "legacy", "vaults", &any, false, true, columns).await;
    let link = Relationship::many_to_one(&keepers).key("keeper").two_way(true).two_way_key("vaults");
    db.create_relationship(&vaults, link).await.unwrap();

    let keeper = [("name", Value::from("Ada")), ("pin", Value::from("related plaintext"))];
    db.create_document(&keepers, document("k1", &[], &keeper)).await.unwrap();
    for id in ["v1", "v2"] {
        let vault = [
            ("title", Value::from(id)),
            ("secret", Value::from("own plaintext")),
            ("codes", strings(&["first plaintext", "second plaintext"])),
            ("keeper", Value::from("k1")),
        ];
        db.create_document(&vaults, document(id, &[], &vault)).await.unwrap();
    }
    db.create_document(&vaults, document("v3", &[], &[("title", Value::from("v3"))])).await.unwrap();
    vaults
}

fn target(queries: &[Query]) -> String {
    let encode = |text: String| {
        text.bytes()
            .map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") })
            .collect::<String>()
    };
    let queries: String = queries.iter().map(|q| format!("&queries[]={}", encode(q.to_json().unwrap()))).collect();
    format!("{VAULTS}?ttl=600{queries}")
}

async fn read(stack: &Stack, target: &str) -> support::Answer {
    let token = support::key(&["documents.read"]);
    stack.get(target, &[("x-appwrite-key", token.as_str())]).await
}

fn status(answer: &support::Answer) -> Option<&str> {
    answer.headers.get("x-appwrite-cache").map(String::as_str)
}

/// Every cached `documents` value of the vaults, as JSON text.
fn cached(cache: &Hashes) -> Vec<String> {
    let key = cache.keys().into_iter().find(|k| k.ends_with(":collection:vaults")).unwrap();
    let fields = cache.fields(&key).into_iter().filter(|field| field.contains(":documents"));
    fields
        .map(|field| {
            assert!(field.contains(":documents:2:"), "{field}");
            let value = utopia_database::value::from_plain(cache.value(&key, &field).unwrap());
            appwrite_core::database::list_cache::json(&value)
        })
        .collect()
}

async fn clear(cache: &Hashes) {
    for key in cache.keys() {
        if key.contains(":collection:vaults") {
            cache.purge(&key, "").await.unwrap();
        }
    }
}

#[utopia_async::test]
async fn a_cached_list_holds_encrypted_values_as_stored() {
    set_encryption_key();
    let cache = Arc::new(Hashes::default());
    let stack = stack_with_cache("encrypted_rows", cache.clone()).await;
    let table = vaults(&stack).await;

    let order = || Query::order_asc("title", None);
    // The selects, what each answer decrypts, and how many envelopes its entry holds.
    let lists: [(&str, Vec<Query>, &[&str], usize); 6] = [
        ("every attribute", vec![order()], &["own", "first", "second"], 6),
        ("nested rows", vec![order(), Query::select(["*", "keeper.*"])], &["own", "first", "second", "related"], 8),
        ("one attribute", vec![order(), Query::select(["title", "codes"])], &["first", "second"], 4),
        ("one nested attribute", vec![order(), Query::select(["title", "keeper.pin"])], &["related"], 2),
        ("no encrypted attribute", vec![order(), Query::select(["title", "keeper.name"])], &[], 0),
        ("distinct", vec![Query::distinct(), Query::select(["title"])], &[], 0),
    ];
    for (name, queries, plain, envelopes) in lists {
        clear(&cache).await;
        let target = target(&queries);
        let miss = read(&stack, &target).await;
        assert_eq!((miss.status, status(&miss)), (200, Some("miss")), "{name}: {}", miss.raw);
        assert_eq!(miss.body["total"], 3, "{name}");
        for value in ["own", "first", "second", "related"] {
            assert_eq!(
                miss.raw.contains(&format!("{value} plaintext")),
                plain.contains(&value),
                "{name}: {}",
                miss.raw
            );
        }

        let entries = cached(&cache);
        assert_eq!(entries.len(), 1, "{name}");
        assert!(!entries[0].contains("plaintext"), "{name}: {}", entries[0]);
        assert_eq!(entries[0].matches(r#"\"key\":\""#).count(), envelopes, "{name}: {}", entries[0]);

        let hit = read(&stack, &target).await;
        assert_eq!((hit.status, status(&hit)), (200, Some("hit")), "{name}: {}", hit.raw);
        assert_eq!(hit.raw, miss.raw, "{name}");

        // Without a ttl, the same rows.
        let plain = read(&stack, &target.replacen("ttl=600", "ttl=0", 1)).await;
        assert_eq!(plain.raw, miss.raw, "{name}");
    }

    // An aggregation reads no encrypted value, also under a name one has.
    clear(&cache).await;
    let count = target(&[Query::count("*", "secret")]);
    let miss = read(&stack, &count).await;
    assert_eq!((miss.status, status(&miss)), (200, Some("miss")), "{}", miss.raw);
    let hit = read(&stack, &count).await;
    assert_eq!((status(&hit), &hit.raw), (Some("hit"), &miss.raw));

    // Nor is one cached that reads an encrypted attribute.
    clear(&cache).await;
    for queries in [vec![Query::count("*", "count"), Query::group_by(["secret"])], vec![Query::max("secret", "last")]] {
        let answer = read(&stack, &target(&queries)).await;
        assert_eq!(status(&answer), None, "{}", answer.raw);
        assert!(cache.keys().iter().all(|k| !k.ends_with(":collection:vaults")), "{}", answer.raw);
    }

    // A customer's text that looks like a stored value is only text, from the cache too.
    clear(&cache).await;
    let db = &stack.seeded.db;
    let lookalike =
        r#"{"data":"AAAA","iv":"000000000000000000000000","tag":"00000000000000000000000000000000","key":"1:9"}"#;
    db.update_document(&table, "v1", document("v1", &[], &[("secret", Value::from(lookalike))])).await.unwrap();
    for expected in ["miss", "hit"] {
        let answer = read(&stack, &target(&[order()])).await;
        assert_eq!((answer.status, status(&answer)), (200, Some(expected)), "{}", answer.raw);
        assert_eq!(answer.body["documents"][0]["secret"], lookalike);
    }

    // The field names the schema as PHP hashes it (tests/unit/Databases/EncryptedRowsTest.php).
    let keepers = &stack.seeded.db.get_collection(&table).await.unwrap();
    let keepers = keepers.attributes().unwrap().iter().find_map(|a| a.relationship.clone()).unwrap().related_collection;
    let own = format!(r#"[["secret","codes"],[["keeper","{keepers}"]],["title","secret","codes","keeper"]]"#);
    let nested = format!(r#"{{"{keepers}":[["pin"],[["vaults","{table}"]],["name","pin","vaults"]],"{table}":{own}}}"#);
    let alone = format!(r#"{{"{table}":{own}}}"#);
    let definition =
        db.get_document(&format!("database_{}", stack.seeded.legacy), "vaults", Vec::new(), false).await.unwrap();
    for (related, schema) in [(true, nested), (false, alone)] {
        let rows = EncryptedRows::of(db, &definition, &table, related).await.unwrap().unwrap();
        assert_eq!(rows.schema().unwrap(), appwrite_core::database::list_cache::md5(&schema), "{schema}");
    }

    // A stored value that does not decrypt fails the list each time and is not cached.
    clear(&cache).await;
    let physical = format!("`{}_{table}`", db.namespace());
    let change = format!("UPDATE {physical} SET secret = '{lookalike}' WHERE _uid = 'v1'");
    db.adapter().raw_query().unwrap().raw_mutation(&change, Default::default()).await.unwrap();
    db.purge_cached_document(&table, "v1").await.unwrap();
    for _ in 0..2 {
        let failed = read(&stack, &target(&[order()])).await;
        assert_eq!(failed.status, 500, "{}", failed.raw);
        assert!(!failed.raw.contains("AAAA"), "{}", failed.raw);
    }
    assert!(cache.keys().iter().all(|k| !k.ends_with(":collection:vaults")));
    remove_databases("encrypted_rows");
}

#[utopia_async::test]
async fn a_projects_own_row_is_decrypted_with_its_key() {
    set_encryption_key();
    let stack = stack_with_cache("encrypted_project_rows", Arc::new(Hashes::default())).await;
    let platform = &stack.seeded.platform;
    platform.authorization().disable();
    platform.create_attribute("projects", encrypted(Attribute::string("secret", 1024))).await.unwrap();
    let secret = [("secret", Value::from("project plaintext"))];
    platform.update_document("projects", "p1", document("p1", &[], &secret)).await.unwrap();

    let attribute = document("secret", &[], &[("filters", strings(&["encrypt"]))]);
    let attributes = Value::Array(Array::from_list(vec![Value::from(attribute)]));
    let definition = document("projects", &[], &[("attributes", attributes)]);
    let rows = EncryptedRows::of(platform, &definition, "projects", false).await.unwrap().unwrap();
    let stored = rows.find(platform.find("projects", Vec::new(), PermissionType::Read)).await.unwrap();
    assert!(!format!("{stored:?}").contains("plaintext"), "{stored:?}");

    let decrypted = rows.decrypt(stored).await.unwrap();
    assert_eq!(decrypted[0].get("secret"), Some(&secret[0].1));
    remove_databases("encrypted_project_rows");
}
