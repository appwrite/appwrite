//! The list cache's keys, fields and values against what PHP computed for the same inputs
//! (`fixtures/list_cache.json`, written by `fixtures/list_cache.php` with the actual
//! `getListCacheKey()`, `getListCacheField()` and the igbinary codec of the Redis cache), byte
//! for byte.

use std::collections::HashSet;
use std::sync::Arc;

use appwrite_core::database::cursor::set_cursor;
use appwrite_databases::Api;
use appwrite_databases::list_cache::{self, DOCUMENTS, OPERATIONS, TOTAL};
use php_std::json::Flags;
use serde_json::Value as Json;
use utopia_database::adapter::memory::Memory;
use utopia_database::value::Ext;
use utopia_database::{Authorization, Database, Document, Query, Value};

fn fixture() -> Json {
    serde_json::from_str(include_str!("fixtures/list_cache.json")).unwrap()
}

/// `new Document(json_decode($json, true))`.
fn document(json: &str) -> Document {
    let decoded = php_std::json::decode_ext::<Ext>(json.as_bytes(), Some(true), 512, Flags::NONE).unwrap();
    let Value::Array(array) = decoded else { panic!("not an object: {json}") };
    Document::new(array).unwrap()
}

/// `array_map(fn ($row) => new Document($row), json_decode($json, true))`.
fn documents(json: &str) -> Vec<Document> {
    let decoded = php_std::json::decode_ext::<Ext>(json.as_bytes(), Some(true), 512, Flags::NONE).unwrap();
    let Value::Array(rows) = decoded else { panic!("not a list: {json}") };
    rows.into_iter()
        .map(|(_, row)| match row {
            Value::Array(row) => Document::new(row).unwrap(),
            other => panic!("not a row: {other:?}"),
        })
        .collect()
}

fn text(value: &Json) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a string: {value}"))
}

#[utopia_async::test]
async fn keys_match_php() {
    let fixture = fixture();
    for case in fixture["keys"].as_array().unwrap() {
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
        let db = Database::new(Arc::new(Memory::new()), cache);
        db.set_namespace(text(&case["namespace"]));
        if let Some(name) = case["cacheName"].as_str() {
            db.set_cache_name(name);
        }
        if let Some(tenant) = case["tenant"].as_i64() {
            db.set_shared_tables(true).set_tenant(Value::Int(tenant));
        }
        let database = document(&case["database"].to_string());
        let key = list_cache::key(&db, &database, text(&case["collectionId"])).await;
        assert_eq!(key, text(&case["key"]), "{case}");
    }
}

#[test]
fn fields_match_php() {
    let fixture = fixture();
    let cursor = document(&fixture["cursor"].to_string());
    let mut checked = 0;
    for row in fixture["fields"].as_array().unwrap() {
        let [collection, roles, queries, expected] = [0, 1, 2, 3].map(|i| text(&row[i]));
        let collection = document(text(&fixture["collections"][collection]));

        let authorization = Authorization::new(true);
        authorization.clean_roles();
        for role in fixture["roles"][roles].as_array().unwrap() {
            authorization.add_role(text(role));
        }
        let raw: Vec<String> =
            fixture["queries"][queries].as_array().unwrap().iter().map(|q| text(q).to_owned()).collect();
        let mut parsed = Query::parse_queries(&raw, false).unwrap();
        if queries.contains("resolved") {
            set_cursor(&mut parsed, cursor.clone());
        }

        let apis = [
            ("databases", Api::Collections),
            ("tablesdb", Api::Tables),
            ("documentsdb", Api::Documents),
            ("vectorsdb", Api::Vectors),
        ];
        let mut fields = HashSet::new();
        for (name, api) in apis {
            for kind in [DOCUMENTS, TOTAL, OPERATIONS] {
                let field = list_cache::field(api, &collection, &authorization.roles(), &parsed, kind);
                assert_eq!(field, format!("{}:{expected}:{kind}", text(&fixture["apis"][name])), "{row}");
                fields.insert(field);
            }
        }
        assert_eq!(fields.len(), 4 * 3, "two APIs share a field: {row}");
        checked += 1;
    }
    assert_eq!(checked, 6 * 7 * 8);
}

#[test]
fn values_match_php() {
    let fixture = fixture();
    let values = &fixture["values"];
    let igbinary = |value: &php_std::Value| php_std::encoding::bin2hex(&php_std::igbinary::serialize(value));

    let documents = documents(text(&values["documentsJson"]));
    assert_eq!(igbinary(&list_cache::documents_value(&documents)), text(&values["documents"]));

    let counts: Vec<i64> = values["operationsList"].as_array().unwrap().iter().map(|c| c.as_i64().unwrap()).collect();
    assert_eq!(igbinary(&list_cache::operations_value(&counts)), text(&values["operations"]));

    let total = values["totalInt"].as_i64().unwrap();
    assert_eq!(igbinary(&list_cache::total_value(total)), text(&values["total"]));
}

/// What a hit reads back: the documents as PHP's `new Document($row)` hydrates them, the counts
/// `recordCachedOperations()` accepts and the total `(int)` casts.
#[test]
fn cached_values_read_back_as_php_reads_them() {
    let fixture = fixture();
    let values = &fixture["values"];
    let decode = |hex: &str| {
        let bytes =
            (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect::<Vec<_>>();
        php_std::igbinary::unserialize(&bytes::Bytes::from(bytes)).unwrap()
    };

    let documents = documents(text(&values["documentsJson"]));
    let cached = list_cache::cached_documents(decode(text(&values["documents"]))).unwrap();
    assert_eq!(cached.len(), documents.len());
    for (cached, document) in cached.iter().zip(&documents) {
        assert_eq!(cached.array_copy(), document.array_copy());
    }

    let counts = list_cache::cached_operations(Some(decode(text(&values["operations"]))), 2);
    assert_eq!(counts, Some(vec![2, 1]));
    // A count per document, each a positive integer, or none are used.
    assert_eq!(list_cache::cached_operations(Some(decode(text(&values["operations"]))), 3), None);
    let zero = php_std::Value::Array([php_std::Value::Int(0)].into_iter().collect());
    assert_eq!(list_cache::cached_operations(Some(zero), 1), None);
    let text_count = php_std::Value::Array([php_std::Value::from("1")].into_iter().collect());
    assert_eq!(list_cache::cached_operations(Some(text_count), 1), None);

    assert_eq!(list_cache::cached_total(Some(decode(text(&values["total"])))), Some(5000));
    assert_eq!(list_cache::cached_total(Some(php_std::Value::Null)), None);
    assert_eq!(list_cache::cached_total(None), None);
}
