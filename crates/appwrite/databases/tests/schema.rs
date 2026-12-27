//! Schema reads through the same HTTP stack and project catalog as the document tests.

mod support;

use std::sync::Arc;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{BoxFuture, Context, DefaultHooks, Hooks, Module};
use appwrite_core::response::rules::{Content, Plain, key as field};
use appwrite_core::unported::HEADER;
use serde_json::json;
use support::{document, key, remove_databases, stack, strings};
use utopia_database::{Database, Document, PermissionType, Value};

#[utopia_async::test]
async fn schema_reads_share_catalogs_and_keep_their_public_names() {
    let stack = stack("schema").await;
    let token = key(&["databases.read", "collections.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    let db = &stack.seeded.db;
    let group = stack.seeded.books.split("_collection_").last().unwrap();
    let database = &stack.seeded.legacy;
    db.create_document(
        "indexes",
        document(
            &format!("{database}_{group}_byTitle"),
            &[],
            &[
                ("databaseInternalId", Value::from(database.as_str())),
                ("collectionInternalId", Value::from(group)),
                ("key", Value::from("byTitle")),
                ("type", Value::from("key")),
                ("status", Value::from("available")),
                ("attributes", strings(&["title"])),
            ],
        ),
    )
    .await
    .unwrap();
    for (root, groups, fields, security) in [
        ("databases", "collections", "attributes", "documentSecurity"),
        ("tablesdb", "tables", "columns", "rowSecurity"),
    ] {
        let root = format!("/v1/{root}");
        let catalog = format!("{root}/legacy/{groups}");
        let books = format!("{catalog}/books");
        for (path, name, id) in [
            (&root, "databases", "legacy"),
            (&catalog, groups, "books"),
            (&format!("{books}/{fields}"), fields, "title"),
            (&format!("{books}/indexes"), "indexes", "byTitle"),
        ] {
            let list = stack.get(path, &headers).await;
            assert_eq!(list.status, 200, "{path} {}", list.raw);
            let items = list.body[name].as_array().unwrap();
            assert_eq!(list.body["total"], items.len());
            let item = stack.get(&format!("{path}/{id}"), &headers).await;
            assert_eq!(item.status, 200, "{path}/{id} {}", item.raw);
            assert!(items.contains(&item.body), "{path} {}", item.raw);
            assert!(item.body.get("databaseInternalId").is_none());
            match id {
                "legacy" => {
                    assert!(item.body.get("database").is_none());
                    assert!(items.iter().all(|d| d["type"] == "legacy" || d["type"] == "tablesdb"));
                }
                "books" => {
                    assert_eq!(item.body[security], false);
                    assert_eq!(item.body[fields][0]["key"], "title");
                    assert_eq!(item.body["indexes"][0][fields][0], "title");
                    assert!(item.body["bytesUsed"].is_number());
                }
                "title" => assert_eq!(item.body["encrypt"], false),
                _ => assert_eq!(item.body[fields][0], "title"),
            }
        }
        let after = |key: &str| query_param(json!({"method":"cursorAfter","values":[key]}));
        let page = stack.get(&format!("{books}/{fields}?total=0&{}", after("title")), &headers).await;
        assert_eq!(page.status, 200, "{}", page.raw);
        assert_eq!(page.body["total"], 0);
        assert_eq!(page.body[fields][0]["key"], "pages");
        assert_eq!(stack.get(&format!("{root}/off"), &headers).await.status, 200);
        assert_eq!(stack.get(&format!("{root}/docs"), &headers).await.body["type"], "database_not_found");
        let page = stack.get(&format!("{books}/indexes?{}", after("byTitle")), &headers).await;
        assert_eq!(page.status, 200, "{}", page.raw);
        assert_eq!(page.body["total"], 1);
        assert_eq!(page.body["indexes"], json!([]));
        let unknown = stack.get(&format!("{books}/{fields}?{}", after("missing")), &headers).await;
        assert_eq!(unknown.body["type"], "general_cursor_not_found");
        let missing = stack.get(&format!("{books}/indexes/missing"), &headers).await;
        assert_eq!(missing.status, 404);
        assert_eq!(missing.body["type"], if groups == "tables" { "column_index_not_found" } else { "index_not_found" });
        for target in [fields, "indexes"] {
            let bad = format!("{root}/missing/{groups}/books/{target}/_bad");
            assert_eq!(stack.get(&bad, &headers).await.status, 400);
            assert_eq!(stack.get(&bad, &[("x-appwrite-key", &key(&["users.read"]))]).await.status, 401);
        }
    }
    remove_databases("schema");
}

/// Renders each database's ID and product, once it has read `collection`.
struct Edition {
    collection: &'static str,
}

impl Hooks for Edition {
    fn database_models<'a>(
        &'a self,
        _context: &'a Context,
        db: &'a Database,
        product: &'a str,
        documents: &'a [Document],
    ) -> BoxFuture<'a, appwrite_core::Result<Option<Vec<Content>>>> {
        Box::pin(async move {
            db.find(self.collection, vec![], PermissionType::Read).await?;
            let render = |document: &Document| {
                let mut content = Content::new();
                content.set(field("$id"), Plain::from(document.id()));
                content.set(field("product"), Plain::from(product));
                content
            };
            Ok(Some(documents.iter().map(render).collect()))
        })
    }
}

/// Cloud's own model answers for every client's response format; without it, and when it cannot be
/// read, no database is answered in CE's.
#[utopia_async::test]
async fn cloud_databases_are_rendered_by_the_edition_or_declined() {
    let pools = support::pools("schema-cloud").await;
    let seeded = support::seed(&pools).await;
    let serve = |hooks: Arc<dyn Hooks>| {
        let pools = pools.clone();
        async move {
            support::platform_configured(
                &pools,
                Arc::new(utopia_cache::Memory::new()),
                support::fake_redis(support::Commands::default()),
                None,
                "cloud",
                hooks,
                |config| config.products = vec![("documentsdb", true)],
            )
            .await
            .module(&appwrite_databases::Databases)
        }
    };
    let declined = serve(Arc::new(DefaultHooks)).await;
    let edition = serve(Arc::new(Edition { collection: "databases" })).await;
    let broken = serve(Arc::new(Edition { collection: "missing" })).await;
    let token = key(&["databases.read", "documentsdb.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    for (root, product, id) in [
        ("/v1/databases", "legacy", "legacy"),
        ("/v1/tablesdb", "tablesdb", "tables"),
        ("/v1/documentsdb", "documentsdb", "docs"),
    ] {
        let one = format!("{root}/{id}");
        for path in [root, &one] {
            let answer = support::get(&declined, path, &headers).await;
            assert_eq!(answer.headers[HEADER], "databaseReplicas", "{path}");
            let answer = support::get(&broken, path, &headers).await;
            assert_eq!(answer.status, 500, "{path} {}", answer.raw);
            assert!(!answer.headers.contains_key(HEADER), "{path}");
        }
        for format in ["1.4.0", "1.7.0", "1.8.0", "1.9.0"] {
            let headers = [headers[0], ("x-appwrite-response-format", format)];
            let expected = json!({"$id": id, "product": product});
            assert_eq!(support::get(&edition, &one, &headers).await.body, expected, "{format}");
            let list = support::get(&edition, root, &headers).await;
            let items = list.body["databases"].as_array().unwrap();
            assert!(items.contains(&expected), "{format} {}", list.raw);
            assert_eq!(list.body["total"], items.len(), "{format}");
        }
        let list = support::get(&edition, root, &headers).await;
        let items = list.body["databases"].as_array().unwrap();
        let cursor = json!({"method": "cursorAfter", "values": [items[0]["$id"]]});
        let page = support::get(&edition, &format!("{root}?total=false&{}", query_param(cursor)), &headers).await;
        assert_eq!(page.body["total"], 0, "{}", page.raw);
        assert_eq!(page.body["databases"].as_array().unwrap(), &items[1..], "{}", page.raw);
        let other = if product == "documentsdb" { "legacy" } else { "docs" };
        let missing = support::get(&edition, &format!("{root}/{other}"), &headers).await;
        assert_eq!(missing.body["type"], "database_not_found");
        // Cloud's product lists take no search, so even one that is too long is ignored.
        let long = support::get(&edition, &format!("{root}?search={}", "a".repeat(257)), &headers).await;
        assert_eq!(long.status, if product == "documentsdb" { 200 } else { 400 }, "{}", long.raw);
    }

    let token = key(&["databases.write"]);
    let headers = [("x-appwrite-key", token.as_str())];
    let handover = |answer: &support::Answer| answer.headers.get(HEADER).cloned();
    // PHP serves what names the compute in any form, in the body or the query.
    for name in ["specification", "replicas", "syncMode"] {
        for value in [json!(null), json!(""), json!("serverless"), json!(0)] {
            let body = json!({"databaseId": "made", "name": "Made", name: value});
            for (method, path) in [("POST", "/v1/tablesdb"), ("PUT", "/v1/tablesdb/tables")] {
                let answer = support::send_json(&edition, method, path, &headers, Some(&body)).await;
                assert_eq!(handover(&answer).as_deref(), Some("databaseReplicas"), "{method} {body}");
            }
        }
        let body = json!({"databaseId": "made", "name": "Made"});
        let answer =
            support::send_json(&edition, "POST", &format!("/v1/tablesdb?{name}="), &headers, Some(&body)).await;
        assert_eq!(handover(&answer).as_deref(), Some("databaseReplicas"), "{name}");
    }
    for (kind, body) in [("application/json", "{\"name\":"), ("application/x-www-form-urlencoded", "name=Made")] {
        let answer = support::send_raw(&edition, "PUT", "/v1/tablesdb/tables", &headers, kind, body.as_bytes()).await;
        assert_eq!(handover(&answer).as_deref(), Some("databaseReplicas"), "{kind}");
    }
    assert!(seeded.db.get_document("databases", "made", vec![], false).await.unwrap().is_empty());
    for (root, product) in [("/v1/databases", "legacy"), ("/v1/tablesdb", "tablesdb")] {
        let id = format!("made-{product}");
        let expected = json!({"$id": id, "product": product});
        let body = json!({"databaseId": id, "name": "Made"});
        let made = support::send_json(&edition, "POST", root, &headers, Some(&body)).await;
        assert_eq!((made.status, &made.body), (201, &expected), "{}", made.raw);
        let path = format!("{root}/{id}");
        let named = support::send_json(&edition, "PUT", &path, &headers, Some(&json!({"name": "Named"}))).await;
        assert_eq!((named.status, &named.body), (200, &expected), "{}", named.raw);
        // What the edition can not render is left to PHP with nothing written.
        let other = json!({"databaseId": format!("other-{product}"), "name": "Other"});
        let other_name = json!({"name": "Other"});
        for (method, path, body) in
            [("POST", root, Some(&other)), ("PUT", path.as_str(), Some(&other_name)), ("DELETE", path.as_str(), None)]
        {
            let answer = support::send_json(&declined, method, path, &headers, body).await;
            assert_eq!(handover(&answer).as_deref(), Some("databaseReplicas"), "{method} {}", answer.raw);
        }
        let row = seeded.db.get_document("databases", &format!("other-{product}"), vec![], false).await.unwrap();
        assert!(row.is_empty());
        let row = seeded.db.get_document("databases", &id, vec![], false).await.unwrap();
        assert_eq!(row.string_or_empty("name"), "Named");
        // PHP serves both writes of a database with a compute of its own.
        let dedicated = format!("dedicated-{product}");
        support::database(&seeded.db, &dedicated, product, true, "mysql://user:secret@compute/db").await;
        let kept = seeded.db.get_document("databases", &dedicated, vec![], false).await.unwrap();
        for (method, body) in [("PUT", Some(json!({"name": "Named"}))), ("DELETE", None)] {
            let answer =
                support::send_json(&edition, method, &format!("{root}/{dedicated}"), &headers, body.as_ref()).await;
            assert_eq!(handover(&answer).as_deref(), Some("dedicatedDatabase"), "{method} {}", answer.raw);
            assert!(!answer.raw.contains("secret"), "{}", answer.raw);
            let row = seeded.db.get_document("databases", &dedicated, vec![], false).await.unwrap();
            assert_eq!(row.string_or_empty("name"), kept.string_or_empty("name"), "{method}");
            assert!(!row.is_empty(), "{method}");
        }
    }
    remove_databases("schema-cloud");
}

/// Every product route PHP keeps in Cloud says so by itself, so a route added later cannot
/// forget it. The bulk writes are sent an operator, which Cloud never serves.
#[utopia_async::test]
async fn cloud_product_routes_carry_their_handover() {
    let pools = support::pools("products-cloud").await;
    let platform = support::platform_configured(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        support::fake_redis(support::Commands::default()),
        None,
        "cloud",
        Arc::new(DefaultHooks),
        |config| {
            config.development = true;
            config.ready_routes = true;
        },
    )
    .await
    .module(&appwrite_databases::Databases);
    let operator = json!({"method": "increment", "attribute": "", "values": [1]});
    let body = json!({"data": {"count": operator}, "documents": [{"$id": "a", "count": operator}]});
    let mut declined = 0;
    for route in appwrite_databases::Databases.routes() {
        let (method, path) = (route.method().as_str(), route.path());
        let Some(rest) = path.strip_prefix("/v1/documentsdb").or_else(|| path.strip_prefix("/v1/vectorsdb")) else {
            continue;
        };
        let write = method != "GET" && rest.contains("/documents") && !rest.ends_with("/query");
        let single = method == "POST" || rest.contains(":documentId");
        let (reason, sent) = match rest {
            "" | "/:databaseId" if method != "GET" => (Some("databaseReplicas"), None),
            _ if write && single => (Some("writeShape"), Some(json!({"data": {"count": 1}}))),
            _ if write => (Some("operator"), Some(body.clone())),
            _ => (None, None),
        };
        let labels = route.labels();
        assert_eq!(labels.before_auth.is_some(), reason.is_some(), "{method} {path}");
        assert_eq!(labels.before_abuse.is_some(), rest.ends_with("/operations"), "{method} {path}");
        let Some(reason) = reason else {
            continue;
        };
        let response = support::send_json(&platform, method, &path.replace(':', ""), &[], sent.as_ref()).await;
        assert_eq!(response.headers.get(HEADER).map(String::as_str), Some(reason), "{method} {path}");
        declined += 1;
    }
    assert_eq!(declined, 22);
    remove_databases("products-cloud");
}

#[utopia_async::test]
async fn cloud_writes_outside_the_served_shape_are_declined_before_authentication() {
    let pools = support::pools("bulk-cloud").await;
    support::seed(&pools).await;
    let platform = support::platform_configured(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        support::fake_redis(support::Commands::default()),
        None,
        "cloud",
        Arc::new(DefaultHooks),
        |config| {
            config.development = true;
            config.ready_routes = true;
        },
    )
    .await
    .module(&appwrite_databases::Databases);
    // Cloud's own route deletes a collection.
    let deleted = support::send_json(&platform, "DELETE", "/v1/databases/legacy/collections/books", &[], None).await;
    assert_eq!(deleted.headers.get(HEADER).map(String::as_str), Some("databaseReplicas"));
    let operator = json!({"method": "increment", "attribute": "", "values": [1]});
    for (path, items) in [
        ("/v1/databases/legacy/collections/books/documents", "documents"),
        ("/v1/tablesdb/legacy/tables/books/rows", "rows"),
    ] {
        let staged = format!("{path}?transactionId=staged");
        let plain = json!({"$id": "a", "count": 1});
        for (method, target, body, reason) in [
            ("DELETE", path, json!({"transactionId": "staged"}), Some("transaction")),
            ("PATCH", staged.as_str(), json!({"data": {"count": 1}}), Some("transaction")),
            ("PATCH", path, json!({"data": {"count": operator}}), Some("operator")),
            ("PATCH", path, json!({"data": {"count": operator.to_string()}}), Some("operator")),
            ("PUT", path, json!({items: [plain, {"$id": "b", "count": operator}]}), Some("operator")),
            ("PATCH", path, json!({"data": json!({"count": operator}).to_string()}), Some("writeShape")),
            ("PUT", path, json!({items: [json!({"$id": "b", "count": operator}).to_string()]}), Some("writeShape")),
            ("PATCH", path, json!({"data": {"count": 1}, "queries": []}), None),
            ("PUT", path, json!({items: [plain]}), None),
            ("PATCH", path, json!({"queries": [operator.to_string()]}), None),
            ("PUT", path, json!({items: []}), None),
            ("DELETE", path, json!({"queries": []}), None),
        ] {
            let response = support::send_json(&platform, method, target, &[], Some(&body)).await;
            assert_eq!(response.headers.get(HEADER).map(String::as_str), reason, "{method} {target} {body}");
            // The project has the tables service disabled: its access check answers 403.
            let checked = matches!(response.status, 401 | 403);
            assert!(reason.is_some() || checked, "{method} {target}: {}", response.raw);
        }
    }
    remove_databases("bulk-cloud");
}

/// Recorded with PHP Response::output at a92fdd5605 and SQLite::getAttributeWidth
/// from utopia-php/database 10.5.1. Single, list and nested outputs matched. Only
/// the relationship differed between APIs. Rust reads the undecoded catalog inputs.
#[utopia_async::test]
async fn schema_models_match_php_on_get_list_and_nested_reads() {
    let stack = stack("schema-models").await;
    let db = &stack.seeded.db;
    let database = stack.seeded.legacy.as_str();
    let collection = db
        .create_document(
            &format!("database_{database}"),
            document(
                "models",
                &[],
                &[
                    ("databaseInternalId", Value::from(database)),
                    ("databaseId", Value::from("legacy")),
                    ("name", Value::from("models")),
                    ("enabled", Value::Bool(true)),
                    ("documentSecurity", Value::Bool(false)),
                ],
            ),
        )
        .await
        .unwrap();
    let group = appwrite_core::database::documents::sequence_text(&collection);
    let fixture: serde_json::Value = serde_json::from_str(include_str!("fixtures/schema.json")).unwrap();
    let cases = fixture["fields"].as_array().unwrap();
    for case in cases {
        let input = &case["input"];
        let key = input["key"].as_str().unwrap();
        let mut attribute = document(
            &format!("{database}_{group}_{key}"),
            &[],
            &[
                ("databaseInternalId", Value::from(database)),
                ("databaseId", Value::from("legacy")),
                ("collectionInternalId", Value::from(group.as_str())),
                ("collectionId", Value::from("models")),
                ("status", Value::from("available")),
                ("array", Value::Bool(false)),
                ("required", Value::Bool(false)),
            ],
        );
        for (name, value) in input.as_object().unwrap() {
            attribute.put(name.as_str(), Value::from_json(value));
        }
        db.create_document("attributes", attribute).await.unwrap();
    }
    let token = key(&["collections.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    for (catalog, fields) in
        [("/v1/databases/legacy/collections", "attributes"), ("/v1/tablesdb/legacy/tables", "columns")]
    {
        let path = format!("{catalog}/models");
        let parent = stack.get(&path, &headers).await;
        assert_eq!(parent.status, 200, "{}", parent.raw);
        assert_eq!(parent.body["bytesUsed"], fixture["bytesUsed"]);
        let list = stack.get(&format!("{path}/{fields}"), &headers).await;
        assert_eq!(list.status, 200, "{}", list.raw);
        assert_eq!(list.body["total"], cases.len());
        assert_eq!(parent.body[fields], list.body[fields]);
        let items = list.body[fields].as_array().unwrap();
        assert_eq!(items.len(), cases.len());
        for case in cases {
            let key = case["input"]["key"].as_str().unwrap();
            let mut item = stack.get(&format!("{path}/{fields}/{key}"), &headers).await;
            assert_eq!(item.status, 200, "{key}: {}", item.raw);
            assert!(items.contains(&item.body), "{fields}/{key}: {}", item.raw);
            for date in ["$createdAt", "$updatedAt"] {
                assert!(!item.body[date].as_str().unwrap().is_empty());
                item.body[date] = "".into();
            }
            let expected =
                if fields == "columns" { case.get("column").unwrap_or(&case["expected"]) } else { &case["expected"] };
            assert_eq!(item.body, *expected, "{fields}/{key}");
        }
    }
    remove_databases("schema-models");
}

#[utopia_async::test]
async fn database_and_collection_search_ignore_zero_like_php_empty() {
    let stack = stack("schema-search").await;
    let db = &stack.seeded.db;
    let catalog = format!("database_{}", stack.seeded.legacy);
    for table in ["databases", &catalog] {
        db.create_index(table, utopia_database::Index::fulltext("_fulltext_search", ["search"])).await.unwrap();
        let mut item = document(
            "match",
            &[],
            &[
                ("name", Value::from("match")),
                ("search", Value::from("library fiction")),
                ("enabled", Value::Bool(true)),
            ],
        );
        if table == "databases" {
            item.put("type", Value::from("legacy"));
        } else {
            item.put("databaseInternalId", Value::from(stack.seeded.legacy.as_str()));
            item.put("databaseId", Value::from("legacy"));
        }
        db.create_document(table, item).await.unwrap();
    }
    let token = key(&["databases.read", "collections.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    for (path, group) in [
        ("/v1/databases", "databases"),
        ("/v1/tablesdb", "databases"),
        ("/v1/databases/legacy/collections", "collections"),
        ("/v1/tablesdb/legacy/tables", "tables"),
    ] {
        let all = stack.get(path, &headers).await;
        assert_eq!(all.status, 200, "{path} {}", all.raw);
        assert!(all.body["total"].as_u64().unwrap() > 1);
        let zero = stack.get(&format!("{path}?search=0"), &headers).await;
        assert_eq!(zero.body, all.body, "{path}");
        let found = stack.get(&format!("{path}?search=fiction"), &headers).await;
        assert_eq!(found.status, 200, "{path} {}", found.raw);
        assert_eq!(found.body["total"], 1);
        assert_eq!(found.body[group][0]["$id"], "match");
    }
    remove_databases("schema-search");
}

#[utopia_async::test]
async fn tables_are_listed_by_row_security_as_php_does() {
    let stack = stack("schema-security").await;
    let catalog = format!("database_{}", stack.seeded.legacy);
    for (id, security) in [("closed", true), ("open", false)] {
        let item = document(
            id,
            &[],
            &[
                ("databaseInternalId", Value::from(stack.seeded.legacy.as_str())),
                ("databaseId", Value::from("legacy")),
                ("name", Value::from(id)),
                ("enabled", Value::Bool(true)),
                ("documentSecurity", Value::Bool(security)),
            ],
        );
        stack.seeded.db.create_document(&catalog, item).await.unwrap();
    }
    let token = key(&["databases.read", "collections.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    let pair = query_param(json!({"method":"equal","attribute":"$id","values":["closed","open"]}));
    let equal = |name: &str, value: serde_json::Value| json!({"method":"equal","attribute":name,"values":[value]});
    for (groups, name, other) in
        [("tables", "rowSecurity", "documentSecurity"), ("collections", "documentSecurity", "rowSecurity")]
    {
        let root = if groups == "tables" { "tablesdb" } else { "databases" };
        let path = format!("/v1/{root}/legacy/{groups}?{pair}");
        let nested = json!({"method":"and","values":[equal(name, json!(true)), equal("enabled", json!(true))]});
        for (query, expected) in [
            (equal(name, json!(true)), vec!["closed"]),
            (
                json!({"method":"or","values":[equal(name, json!(false)), equal("name", json!("missing"))]}),
                vec!["open"],
            ),
            (json!({"method":"or","values":[nested, equal("name", json!("missing"))]}), vec!["closed"]),
            (json!({"method":"orderDesc","attribute":name}), vec!["closed", "open"]),
            (json!({"method":"orderAsc","attribute":name}), vec!["open", "closed"]),
        ] {
            let list = stack.get(&format!("{path}&{}", query_param(query.clone())), &headers).await;
            assert_eq!(list.status, 200, "{groups} {query} {}", list.raw);
            assert_eq!(list.body["total"], expected.len(), "{groups} {query}");
            let ids: Vec<_> =
                list.body[groups].as_array().unwrap().iter().map(|t| t["$id"].as_str().unwrap()).collect();
            assert_eq!(ids, expected, "{groups} {query}");
        }
        // Each API knows only its own name.
        let list = stack.get(&format!("{path}&{}", query_param(equal(other, json!(true)))), &headers).await;
        assert_eq!(list.status, 400, "{groups} {}", list.raw);
        assert_eq!(list.body["type"], "general_argument_invalid", "{groups} {}", list.raw);
    }
    remove_databases("schema-security");
}

fn query_param(query: serde_json::Value) -> String {
    format!("queries[]={}", php_std::encoding::urlencode(query.to_string().as_bytes()))
}

#[utopia_async::test]
async fn schema_lists_render_order_and_query_failures_as_php_does() {
    let stack = stack("schema-errors").await;
    let db = &stack.seeded.db;
    let database = stack.seeded.legacy.as_str();
    let group = stack.seeded.books.split("_collection_").last().unwrap();
    // The cursor lacks name on the first two catalogs, size on title and type on byTitle.
    db.create_document("databases", document("unnamed", &[], &[("type", Value::from("legacy"))])).await.unwrap();
    db.create_document(
        &format!("database_{database}"),
        document(
            "unnamed",
            &[],
            &[("databaseInternalId", Value::from(database)), ("databaseId", Value::from("legacy"))],
        ),
    )
    .await
    .unwrap();
    db.create_document(
        "indexes",
        document(
            &format!("{database}_{group}_byTitle"),
            &[],
            &[
                ("databaseInternalId", Value::from(database)),
                ("collectionInternalId", Value::from(group)),
                ("key", Value::from("byTitle")),
            ],
        ),
    )
    .await
    .unwrap();
    let token = key(&["databases.read", "collections.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    for (root, groups, fields, unit, items) in [
        ("databases", "collections", "attributes", "attribute", "documents"),
        ("tablesdb", "tables", "columns", "column", "rows"),
    ] {
        let root = format!("/v1/{root}");
        let catalog = format!("{root}/legacy/{groups}");
        let attributes = format!("{catalog}/books/{fields}");
        let indexes = format!("{catalog}/books/indexes");
        for (path, order, id, field, rows) in [
            (&root, "name", "unnamed", "column", "rows"),
            (&catalog, "name", "unnamed", "attribute/column", "documents/rows"),
            (&attributes, "size", "title", unit, items),
            (&indexes, "type", "byTitle", unit, items),
        ] {
            let sort = query_param(json!({"method":"orderAsc","attribute":order}));
            let cursor = query_param(json!({"method":"cursorAfter","values":[id]}));
            let response = stack.get(&format!("{path}?{sort}&{cursor}"), &headers).await;
            assert_eq!(response.status, 400, "{path} {}", response.raw);
            assert_eq!(response.body["type"], "database_query_order_null", "{path} {}", response.raw);
            let name = if path == catalog.as_str() { String::new() } else { format!(" '{order}'") };
            assert_eq!(
                response.body["message"],
                format!(
                    "The order {field}{name} had a null value. Cursor pagination requires all {rows} order {field} values are non-null."
                ),
                "{path}"
            );
        }
        // key is allowed by the route validator, but has no fulltext index.
        let search = query_param(json!({"method":"search","attribute":"key","values":["title"]}));
        for (path, message) in [
            (&attributes, "The query's syntax is invalid. Please check the query and try again."),
            (&indexes, r#"Searching by attribute "key" requires a fulltext index."#),
        ] {
            let response = stack.get(&format!("{path}?{search}"), &headers).await;
            assert_eq!(response.status, 400, "{path} {}", response.raw);
            assert_eq!(response.body["type"], "general_query_invalid", "{path} {}", response.raw);
            assert_eq!(response.body["message"], message, "{path}");
        }
    }
    remove_databases("schema-errors");
}
