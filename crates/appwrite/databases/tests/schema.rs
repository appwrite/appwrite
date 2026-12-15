//! Schema reads through the same HTTP stack and project catalog as the document tests.

mod support;

use std::sync::Arc;

use appwrite_core::platform::DefaultHooks;
use appwrite_core::unported::HEADER;
use support::{document, key, remove_databases, stack, strings};
use utopia_database::Value;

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
        let transactions =
            stack.get(&format!("{root}/transactions"), &[("x-appwrite-key", &key(&["documents.read"]))]).await;
        assert_eq!(transactions.headers[HEADER], "transactionList");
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
        let after = |key: &str| {
            let query = serde_json::json!({"method":"cursorAfter","values":[key]}).to_string();
            format!("queries[]={}", php_std::encoding::urlencode(query.as_bytes()))
        };
        let page = stack.get(&format!("{books}/{fields}?total=0&{}", after("title")), &headers).await;
        assert_eq!(page.status, 200, "{}", page.raw);
        assert_eq!(page.body["total"], 0);
        assert_eq!(page.body[fields][0]["key"], "pages");
        assert_eq!(stack.get(&format!("{root}/off"), &headers).await.status, 200);
        assert_eq!(stack.get(&format!("{root}/docs"), &headers).await.body["type"], "database_not_found");
        let page = stack.get(&format!("{books}/indexes?{}", after("byTitle")), &headers).await;
        assert_eq!(page.status, 200, "{}", page.raw);
        assert_eq!(page.body["total"], 1);
        assert_eq!(page.body["indexes"], serde_json::json!([]));
        let unknown = stack.get(&format!("{books}/{fields}?{}", after("missing")), &headers).await;
        assert_eq!(unknown.body["type"], "general_cursor_not_found");
        let missing = stack.get(&format!("{books}/indexes/missing"), &headers).await;
        assert_eq!(missing.status, 404);
        assert_eq!(missing.body["type"], if groups == "tables" { "column_index_not_found" } else { "index_not_found" });
        let bad = format!("{root}/missing/{groups}/books/{fields}/_bad");
        assert_eq!(stack.get(&bad, &headers).await.status, 400);
        assert_eq!(stack.get(&bad, &[("x-appwrite-key", &key(&["users.read"]))]).await.status, 401);
    }
    remove_databases("schema");
}

#[utopia_async::test]
async fn cloud_database_models_are_declined_before_authentication() {
    let pools = support::pools("schema-cloud").await;
    let platform = support::platform_with(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        support::fake_redis(support::Commands::default()),
        None,
        "cloud",
        Arc::new(DefaultHooks),
    )
    .await
    .module(&appwrite_databases::Databases);
    for path in ["/v1/databases", "/v1/databases/legacy", "/v1/tablesdb", "/v1/tablesdb/tables"] {
        let response = support::get(&platform, path, &[]).await;
        assert_eq!(response.headers[HEADER], "databaseReplicas");
    }
    remove_databases("schema-cloud");
}
