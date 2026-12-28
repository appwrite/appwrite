//! Each route the module serves against the PHP action that serves it today
//! (`src/Appwrite/Platform/Modules/Databases/Http`): method and path, SDK namespace and name,
//! scopes, groups, the `resourceType` and `usage.resource` labels, and the params in declaration
//! order.

use std::path::{Path, PathBuf};

use appwrite_core::platform::Module;
use appwrite_databases::{Api, Databases};

/// A PHP action, as its source declares it.
#[derive(Debug)]
struct Action {
    file: PathBuf,
    method: String,
    name: String,
    sdk: Option<String>,
    namespace: &'static str,
    scopes: Vec<String>,
    groups: Vec<String>,
    resource_type: Option<String>,
    usage_resource: String,
    params: Vec<String>,
    event: Option<String>,
    audit: Option<(String, String)>,
    /// Each `Limit::attempts()`'s limit and window, in seconds.
    abuse: Vec<(i64, i64)>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The quoted strings after each `marker`.
fn quoted(source: &str, marker: &str) -> Vec<String> {
    source.split(marker).skip(1).filter_map(|rest| rest.split_once('\'').map(|(value, _)| value.to_owned())).collect()
}

/// The strings of a label: `'a'` or `['a', 'b']`.
fn label(source: &str, name: &str) -> Vec<String> {
    let marker = format!("->label('{name}', ");
    let Some((_, rest)) = source.split_once(&marker) else { return Vec::new() };
    let value = match rest.strip_prefix('[') {
        Some(list) => list.split_once(']').unwrap().0,
        None => rest.split_once(')').unwrap().0,
    };
    value.split(',').map(|item| item.trim().trim_matches('\'').to_owned()).filter(|item| !item.is_empty()).collect()
}

/// The `abuse` label's limits: `APP_LIMIT_WRITE_RATE_DEFAULT` (60), times 2 where it says so,
/// per `APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT` (60) seconds.
fn abuse(source: &str) -> Vec<(i64, i64)> {
    let Some((_, rest)) = source.split_once("->label('abuse', [") else { return Vec::new() };
    let label = rest.split_once("])").unwrap().0;
    label
        .split("Limit::attempts(")
        .skip(1)
        .map(|limit| {
            let limit = limit.split_once("], ").unwrap().1;
            let count = if limit.starts_with("APP_LIMIT_WRITE_RATE_DEFAULT * 2") { 120 } else { 60 };
            assert!(limit.contains("seconds: APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT"), "{limit}");
            (count, 60)
        })
        .collect()
}

/// The actions under `directory` by their path.
fn actions(directory: &Path, found: &mut Vec<(String, Action)>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            actions(&path, found);
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let Some(http_path) = quoted(&source, "->setHttpPath('").into_iter().next() else { continue };
        let method = source
            .split_once("setHttpMethod(self::HTTP_REQUEST_METHOD_")
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(method, _)| method.to_owned())
            .unwrap_or_default();
        let name = source
            .split_once("function getName(): string")
            .and_then(|(_, rest)| quoted(rest, "return '").into_iter().next())
            .unwrap_or_default();
        let namespace = match http_path.split('/').nth(2) {
            Some("tablesdb") => "tablesDB",
            Some("documentsdb") => "documentsDB",
            Some("vectorsdb") => "vectorsDB",
            Some("embeddings") => "embeddings",
            _ => "databases",
        };
        let groups = source
            .split_once("->groups([")
            .map(|(_, rest)| rest.split_once("])").unwrap().0)
            .map(|groups| groups.split(',').map(|g| g.trim().trim_matches('\'').to_owned()).collect())
            .unwrap_or_default();
        let resource_type = label(&source, "resourceType").into_iter().next();
        let action = Action {
            file: path.clone(),
            method,
            name,
            // `name: self::getName()` where the action and its SDK method share a name.
            sdk: quoted(&source, " name: '").into_iter().next(),
            namespace,
            scopes: label(&source, "scope"),
            groups,
            resource_type,
            usage_resource: label(&source, "usage.resource").into_iter().next().unwrap_or_default(),
            params: quoted(&source, "->param('"),
            event: quoted(&source, "->label('event', '").into_iter().next(),
            audit: quoted(&source, "->label('audits.event', '")
                .into_iter()
                .next()
                .zip(quoted(&source, "->label('audits.resource', '").into_iter().next()),
            abuse: abuse(&source),
        };
        found.push((http_path, action));
    }
}

#[test]
fn every_route_is_its_php_action() {
    let mut php = Vec::new();
    actions(&root().join("src/Appwrite/Platform/Modules/Databases/Http"), &mut php);
    for route in Databases.routes() {
        let matches: Vec<&Action> = php
            .iter()
            .filter(|(path, action)| path == route.path() && action.method == route.method().as_str())
            .map(|(_, a)| a)
            .collect();
        let [action] = matches[..] else { panic!("{}: {} PHP actions", route.path(), matches.len()) };
        let at = action.file.display();
        assert_eq!(action.method, route.method().as_str(), "{at}");
        assert_eq!(action.name, route.name(), "{at}");
        let sdk = action.sdk.as_deref().unwrap_or(&action.name);
        assert_eq!(sdk, route.sdk_method(), "{at}");
        assert_eq!(action.namespace, route.namespace(), "{at}");
        assert_eq!(action.scopes, route.scopes(), "{at}");
        let groups: Vec<String> = route.groups().iter().map(|g| format!("{g:?}").to_lowercase()).collect();
        assert_eq!(action.groups, groups, "{at}");
        let (constant, value) = match action.namespace {
            "embeddings" => ("RESOURCE_TYPE_EMBEDDINGS_TEXT", "embeddingsText"),
            _ => ("RESOURCE_TYPE_DATABASES", "databases"),
        };
        assert_eq!(action.resource_type.as_deref(), Some(constant), "{at}");
        assert_eq!(route.labels().resource_type, Some(value), "{at}");
        assert_eq!(action.usage_resource, route.labels().usage_resource, "{at}");
        assert_eq!(action.event.as_deref(), route.event(), "{at}");
        assert_eq!(action.audit, route.audit().map(|a| (a.event.to_owned(), a.resource.to_owned())), "{at}");
        let limits: Vec<(i64, i64)> = route.labels().abuse.iter().map(|l| (l.limit, l.seconds)).collect();
        assert_eq!(action.abuse, limits, "{at}");
        for limit in route.labels().abuse {
            let by: Vec<String> = limit.by.iter().map(ToString::to_string).collect();
            assert_eq!(by, ["ip", "method", "url", "userId"], "{at}");
        }

        // Product reads use their own validators, without the legacy database's project injections.
        let product = matches!(action.namespace, "documentsDB" | "vectorsDB");
        if route.method().as_str() == "GET" && (product || !route.is_rust()) {
            let spec = route.spec().expect("reads declare their SDK contract");
            let fields = spec["params"].as_array().unwrap();
            let names: Vec<_> = fields.iter().map(|field| field["name"].as_str().unwrap()).collect();
            assert_eq!(action.params, names, "{at}");
            assert_eq!(spec["responses"][0]["code"], 200, "{at}");
            if sdk == "getTransaction" {
                assert_eq!(fields[0]["validator"], "UID", "{at}");
                assert!(fields[0].get("injections").is_none(), "{at}");
                assert_eq!(spec["responses"][0]["model"], "transaction", "{at}");
            } else if sdk == "listTransactions" {
                assert_eq!(spec["responses"][0]["model"], "transactionList", "{at}");
            }
            continue;
        }

        let api = if route.namespace() == "tablesDB" { Api::Tables } else { Api::Collections };
        let group = api.group_param();
        let spec = route.spec();
        let field = [
            "/v1/databases/:databaseId/collections/:collectionId/attributes/",
            "/v1/tablesdb/:databaseId/tables/:tableId/columns/",
        ]
        .iter()
        .find_map(|fields| route.path().strip_prefix(fields));
        let field_write = match route.method().as_str() {
            "POST" => field.is_some_and(|kind| !kind.contains('/')),
            "PATCH" => field.and_then(|kind| kind.strip_suffix("/:key")).is_some_and(|kind| !kind.contains('/')),
            "DELETE" => field == Some(":key"),
            _ => false,
        };
        let index_write = matches!(
            (route.method().as_str(), route.path()),
            ("POST", "/v1/databases/:databaseId/collections/:collectionId/indexes")
                | ("DELETE", "/v1/databases/:databaseId/collections/:collectionId/indexes/:key")
                | ("POST", "/v1/tablesdb/:databaseId/tables/:tableId/indexes")
                | ("DELETE", "/v1/tablesdb/:databaseId/tables/:tableId/indexes/:key")
        );
        let params: Vec<&str> = match route.method().as_str() {
            "GET" if matches!(sdk, "listTransactions" | "getTransaction") => {
                let spec = spec.as_ref().expect("transaction reads declare their SDK contract");
                let model = if sdk == "getTransaction" {
                    assert_eq!(spec["params"][0]["validator"], "UID", "{at}");
                    assert_eq!(spec["params"][0]["injections"][0], "dbForProject", "{at}");
                    "transaction"
                } else {
                    "transactionList"
                };
                assert_eq!(spec["responses"][0]["code"], 200, "{at}");
                assert_eq!(spec["responses"][0]["model"], model, "{at}");
                spec["params"].as_array().unwrap().iter().map(|param| param["name"].as_str().unwrap()).collect()
            }
            "PUT" if matches!(sdk, "updateCollection" | "updateTable") => {
                let spec = spec.as_ref().expect("collection and table updates declare SDK contracts");
                let project = matches!(action.namespace, "databases" | "tablesDB");
                let params = spec["params"].as_array().unwrap();
                let field = |name: &str| params.iter().find(|p| p["name"] == name).unwrap();
                assert_eq!(field("name")["optional"], project, "{at}");
                assert_eq!(field("permissions")["nullable"], project, "{at}");
                let security = field(if sdk == "updateTable" { "rowSecurity" } else { "documentSecurity" });
                assert_eq!(security["loose"], true, "{at}");
                assert_eq!(field("enabled")["loose"], false, "{at}");
                if action.namespace == "vectorsDB" {
                    assert_eq!(field("dimension")["max"], 16000, "{at}");
                } else {
                    assert_eq!(field("purge")["default"], false, "{at}");
                }
                let model = match action.namespace {
                    "tablesDB" => "table",
                    "vectorsDB" => "vectorsdbCollection",
                    _ => "collection",
                };
                assert_eq!(spec["responses"][0]["code"], 200, "{at}");
                assert_eq!(spec["responses"][0]["model"], model, "{at}");
                params.iter().map(|param| param["name"].as_str().unwrap()).collect()
            }
            "POST" | "PUT" | "PATCH" | "DELETE"
                if !route.is_rust()
                    || field_write
                    || index_write
                    || matches!(sdk, "create" | "update" | "delete" | "createCollection" | "createTable") =>
            {
                let spec = spec.as_ref().expect("PHP writes declare their SDK contract");
                if matches!(
                    sdk,
                    "createEnumAttribute" | "updateEnumAttribute" | "createEnumColumn" | "updateEnumColumn"
                ) {
                    let create = route.method().as_str() == "POST";
                    let elements = &spec["params"][3];
                    assert_eq!(elements["name"], "elements", "{at}");
                    assert_eq!(
                        elements["default"],
                        if create { serde_json::json!([]) } else { serde_json::Value::Null },
                        "{at}"
                    );
                    assert_eq!(elements["max"], 255, "{at}");
                    assert_eq!(elements["arrayMax"], 100, "{at}");
                    let default = &spec["params"][5];
                    assert_eq!(default["example"], "active", "{at}");
                    assert_eq!(default["nullable"], true, "{at}");
                    assert_eq!(default["optional"], create, "{at}");
                } else if let Some((validator, example)) = match sdk {
                    "createDatetimeAttribute"
                    | "updateDatetimeAttribute"
                    | "createDatetimeColumn"
                    | "updateDatetimeColumn" => {
                        assert_eq!(spec["params"][4]["injections"][0], "dbForProject", "{at}");
                        Some(("ProjectDatetime", "2020-10-15T06:38:00.000+00:00"))
                    }
                    "createEmailAttribute" | "updateEmailAttribute" | "createEmailColumn" | "updateEmailColumn" => {
                        Some(("Email", "email@example.com"))
                    }
                    "createIpAttribute" | "updateIpAttribute" | "createIpColumn" | "updateIpColumn" => {
                        Some(("IP", "192.0.2.0"))
                    }
                    "createUrlAttribute" | "updateUrlAttribute" | "createUrlColumn" | "updateUrlColumn" => {
                        Some(("URL", "https://example.com"))
                    }
                    _ => None,
                } {
                    let default = &spec["params"][4];
                    assert_eq!(default["validator"], validator, "{at}");
                    assert_eq!(default["example"], example, "{at}");
                    assert_eq!(default["nullable"], true, "{at}");
                    assert_eq!(default["optional"], route.method().as_str() == "POST", "{at}");
                } else if matches!(
                    sdk,
                    "createBooleanAttribute" | "updateBooleanAttribute" | "createBooleanColumn" | "updateBooleanColumn"
                ) {
                    let create = route.method().as_str() == "POST";
                    let params = spec["params"].as_array().unwrap();
                    assert_eq!(params[3]["loose"], false, "{at}");
                    assert_eq!(params[4]["nullable"], true, "{at}");
                    assert_eq!(params[4]["optional"], create, "{at}");
                    assert_eq!(params[4]["loose"], false, "{at}");
                    assert_eq!(params[5]["name"], if create { "array" } else { "newKey" }, "{at}");
                    assert_eq!(spec["responses"][0]["code"], if create { 202 } else { 200 }, "{at}");
                } else if matches!(
                    sdk,
                    "createFloatAttribute"
                        | "updateFloatAttribute"
                        | "createFloatColumn"
                        | "updateFloatColumn"
                        | "createIntegerAttribute"
                        | "updateIntegerAttribute"
                        | "createIntegerColumn"
                        | "updateIntegerColumn"
                        | "createBigIntAttribute"
                        | "updateBigIntAttribute"
                        | "createBigIntColumn"
                        | "updateBigIntColumn"
                ) {
                    let create = route.method().as_str() == "POST";
                    let validator = if sdk.contains("Float") { "Float" } else { "Int64" };
                    let params = spec["params"].as_array().unwrap();
                    for field in &params[4..7] {
                        assert_eq!(field["validator"], validator, "{at}");
                        assert_eq!(field["nullable"], true, "{at}");
                        assert_eq!(field["optional"], create || field["name"] != "default", "{at}");
                    }
                    assert_eq!(spec["responses"][0]["code"], if create { 202 } else { 200 }, "{at}");
                } else if matches!(
                    spec["responses"][0]["model"].as_str(),
                    Some(
                        "attributeString"
                            | "attributeVarchar"
                            | "attributeText"
                            | "attributeMediumtext"
                            | "attributeLongtext"
                            | "columnString"
                            | "columnVarchar"
                            | "columnText"
                            | "columnMediumtext"
                            | "columnLongtext"
                    )
                ) {
                    let create = route.method().as_str() == "POST";
                    let params = spec["params"].as_array().unwrap();
                    let default = params.iter().find(|p| p["name"] == "default").unwrap();
                    assert_eq!(default["nullable"], true, "{at}");
                    assert_eq!(default["optional"], create, "{at}");
                    assert_eq!(default["min"], 0, "{at}");
                    assert_eq!(default["max"], 0, "{at}");
                    let size = params.iter().find(|p| p["name"] == "size");
                    assert_eq!(size.is_some(), sdk.contains("String") || sdk.contains("Varchar"), "{at}");
                    if let Some(size) = size {
                        assert_eq!(size["optional"], !create, "{at}");
                        assert_eq!(size["nullable"], !create, "{at}");
                        assert_eq!(size["max"], if sdk.contains("String") { 1_073_741_824 } else { 16_381 }, "{at}");
                    }
                } else if let Some(kind) = ["Line", "Point", "Polygon"].into_iter().find(|kind| sdk.contains(kind)) {
                    let params = spec["params"].as_array().unwrap();
                    let default = params.iter().find(|p| p["name"] == "default").unwrap();
                    assert_eq!(default["validator"], kind, "{at}");
                    assert_eq!(default["nullable"], true, "{at}");
                    assert_eq!(default["optional"], true, "{at}");
                    assert!(!params.iter().any(|p| p["name"] == "array"), "{at}");
                } else if sdk.contains("Relationship") {
                    let create = route.method().as_str() == "POST";
                    let params = spec["params"].as_array().unwrap();
                    let on_delete = params.iter().find(|p| p["name"] == "onDelete").unwrap();
                    assert_eq!(on_delete["default"].as_str(), create.then_some("restrict"), "{at}");
                    assert_eq!(on_delete["nullable"], sdk == "updateRelationshipColumn", "{at}");
                    assert_eq!(on_delete["enum"]["name"], "RelationMutate", "{at}");
                    if create {
                        assert_eq!(params[3]["enum"]["name"], "RelationshipType", "{at}");
                        assert_eq!(params[4]["loose"], false, "{at}");
                    }
                } else if sdk == "createQuery" {
                    assert_eq!(spec["params"][2]["max"], 0, "{at}");
                    assert_eq!(spec["params"][5]["max"], 86_400, "{at}");
                    assert_eq!(spec["responses"][0]["model"], "documentList", "{at}");
                } else if sdk == "createTextEmbeddings" {
                    assert_eq!(spec["params"][0]["injections"][0], "plan", "{at}");
                    assert_eq!(spec["params"][1]["default"], "nomic-embed-text", "{at}");
                    assert_eq!(spec["sdkMethods"][0]["sdkSummary"], "Create Text Embedding", "{at}");
                    assert_eq!(spec["responses"][0]["model"], "embeddingList", "{at}");
                } else if matches!(sdk, "createCollection" | "createTable") {
                    let params = spec["params"].as_array().unwrap();
                    assert_eq!(spec["responses"][0]["code"], 201, "{at}");
                    assert_eq!(params[1]["validator"], "CustomId", "{at}");
                    assert_eq!(params[1]["injections"][0], "dbForProject", "{at}");
                    if action.namespace == "vectorsDB" {
                        assert_eq!(params[3]["name"], "dimension", "{at}");
                        assert_eq!(params[3]["optional"], false, "{at}");
                    } else {
                        for param in &params[6..8] {
                            assert_eq!(param["validator"], "JSONObject", "{at}");
                            assert_eq!(param["arrayMax"], 100, "{at}");
                        }
                    }
                } else if sdk == "createDocument" {
                    let methods = spec["sdkMethods"].as_array().unwrap();
                    assert_eq!(methods.len(), 2, "{at}");
                    assert_eq!(methods[0]["sdk"], "createDocument", "{at}");
                    assert_eq!(methods[1]["sdk"], "createDocuments", "{at}");
                    assert_eq!(methods[1]["responses"][0]["model"], "documentList", "{at}");
                    for method in methods {
                        for param in method["parameters"].as_array().unwrap() {
                            assert!(
                                spec["params"].as_array().unwrap().iter().any(|field| field["name"] == param["name"]),
                                "{at}"
                            );
                        }
                    }
                    assert_eq!(spec["params"][5]["optional"], true, "{at}");
                    assert_eq!(methods[1]["parameters"][2]["optional"], false, "{at}");
                } else if matches!(sdk, "updateDocument" | "upsertDocument") {
                    let custom = action.namespace == "vectorsDB" && sdk == "upsertDocument";
                    assert_eq!(spec["params"][2]["validator"], if custom { "CustomId" } else { "UID" }, "{at}");
                    assert_eq!(spec["params"][2].get("injections").is_some(), custom, "{at}");
                    assert_eq!(
                        spec["params"][4]["allowed"],
                        serde_json::json!(["read", "update", "delete", "write"]),
                        "{at}"
                    );
                    assert_eq!(spec["params"][4]["max"], 100, "{at}");
                    assert_eq!(spec["responses"][0]["code"], if sdk == "upsertDocument" { 201 } else { 200 }, "{at}");
                } else if matches!(sdk, "updateDocuments" | "updateRows") {
                    assert_eq!(spec["responses"][0]["code"], 200, "{at}");
                    assert_eq!(spec["params"][2]["validator"], "JSONObject", "{at}");
                    assert!(spec["params"][3].get("example").is_none(), "{at}");
                    assert!(spec["requestExamples"]["updateSelected"]["value"]["data"].is_object(), "{at}");
                } else if matches!(sdk, "upsertDocuments" | "upsertRows") {
                    assert_eq!(spec["sdkAliases"], serde_json::json!([]), "{at}");
                    assert_eq!(spec["responses"][0]["code"], 201, "{at}");
                    assert_eq!(spec["params"][2]["validator"], "DocumentBatch", "{at}");
                    assert_eq!(spec["params"][2]["injections"][0], "plan", "{at}");
                    assert_ne!(spec["params"][2]["optional"], true, "{at}");
                } else if matches!(sdk, "deleteDocuments" | "deleteRows") {
                    assert_eq!(spec["contentType"], "application/json", "{at}");
                    assert_eq!(spec["responses"][0]["code"], 200, "{at}");
                    assert_eq!(
                        spec["responses"][0]["model"],
                        if sdk == "deleteRows" { "rowList" } else { "documentList" },
                        "{at}"
                    );
                    assert_eq!(spec["params"][2]["arrayMax"], 100, "{at}");
                    assert_eq!(spec["params"][2]["max"], 4096, "{at}");
                    assert_eq!(spec["params"][3]["optional"], true, "{at}");
                } else if route.method().as_str() == "DELETE" {
                    assert_eq!(spec["contentType"], "", "{at}");
                    assert_eq!(spec["responses"][0]["code"], 204, "{at}");
                    if sdk != "delete" {
                        let project = matches!(action.namespace, "databases" | "tablesDB");
                        for param in spec["params"].as_array().unwrap() {
                            if sdk == "deleteDocument" && param["name"] == "transactionId" {
                                assert_eq!(param["default"], serde_json::Value::Null, "{at}");
                                assert_eq!(param["optional"], true, "{at}");
                            } else {
                                assert_eq!(param["default"], "", "{at}");
                            }
                            assert_eq!(param.get("injections").is_some(), project, "{at}");
                        }
                    }
                } else if sdk == "createIndex" {
                    assert_eq!(spec["responses"][0]["code"], 202, "{at}");
                    let project = action.namespace != "vectorsDB";
                    for param in &spec["params"].as_array().unwrap()[..5] {
                        if param["name"] != "type" {
                            assert_eq!(param.get("injections").is_some(), project, "{at}");
                        }
                    }
                    assert_eq!(spec["params"][4]["validator"], "IndexAttribute", "{at}");
                    assert_eq!(spec["params"][5]["strict"], false, "{at}");
                    assert_eq!(spec["params"][5]["enum"]["name"], "OrderBy", "{at}");
                    assert_eq!(spec["params"][6]["validator"], "IndexLength", "{at}");
                } else if matches!(sdk, "incrementDocumentAttribute" | "decrementDocumentAttribute") {
                    assert_eq!(spec["params"][4]["default"], 1, "{at}");
                    assert_eq!(spec["params"][5]["validator"], "Numeric", "{at}");
                    assert_eq!(spec["params"][6]["default"], serde_json::Value::Null, "{at}");
                    assert_eq!(spec["responses"][0]["model"], "document", "{at}");
                } else if sdk == "createOperations" {
                    assert_eq!(spec["params"][1]["validator"], "DocumentOperations", "{at}");
                    assert_eq!(spec["responses"][0]["code"], 201, "{at}");
                    assert_eq!(spec["responses"][0]["model"], "transaction", "{at}");
                } else if sdk == "createTransaction" {
                    assert_eq!(spec["params"][0]["default"], 300, "{at}");
                } else if sdk == "updateTransaction" {
                    for flag in ["commit", "rollback"] {
                        let param = spec["params"].as_array().unwrap().iter().find(|p| p["name"] == flag).unwrap();
                        assert_eq!(param["loose"], false, "{at}");
                    }
                } else {
                    assert_eq!(spec["params"][2]["loose"], false, "{at}");
                }
                spec["params"].as_array().unwrap().iter().map(|param| param["name"].as_str().unwrap()).collect()
            }
            "DELETE" if sdk == "deleteTransaction" => {
                let spec = spec.as_ref().expect("transaction deletion declares its project identifier");
                assert_eq!(spec["params"][0]["injections"][0], "dbForProject", "{at}");
                assert_eq!(spec["responses"][0]["code"], 204, "{at}");
                spec["params"].as_array().unwrap().iter().map(|param| param["name"].as_str().unwrap()).collect()
            }
            "POST" if route.path().ends_with("/transactions") => {
                let spec = spec.as_ref().expect("transaction creation declares TTL");
                assert_eq!(spec["params"][0]["default"], 300, "{at}");
                assert_eq!(spec["params"][0]["min"], 60, "{at}");
                assert_eq!(spec["params"][0]["max"], 3600, "{at}");
                assert_eq!(spec["responses"][0]["code"], 201, "{at}");
                vec!["ttl"]
            }
            "POST" if route.path().ends_with("/operations") => {
                let spec = spec.as_ref().expect("transaction operations declare the batch");
                assert_eq!(spec["params"][0]["injections"][0], "dbForProject", "{at}");
                assert_eq!(spec["params"][1]["validator"], "TransactionOperations", "{at}");
                assert_eq!(
                    spec["params"][1]["type"],
                    if action.namespace == "databases" { "legacy" } else { "tablesdb" },
                    "{at}"
                );
                assert_eq!(spec["responses"][0]["code"], 201, "{at}");
                assert_eq!(spec["responses"][0]["model"], "transaction", "{at}");
                vec!["transactionId", "operations"]
            }
            "PATCH" if route.path().ends_with("/transactions/:transactionId") => {
                vec!["transactionId", "commit", "rollback"]
            }
            _ if route.path().ends_with("/transactions/:transactionId") => vec!["transactionId"],
            "GET" if sdk == "list" => {
                let spec = spec.as_ref().expect("database lists declare their SDK contract");
                assert_eq!(spec["params"][0]["validator"], "Databases", "{at}");
                assert_eq!(spec.get("sdkAliases").is_some(), api == Api::Collections, "{at}");
                vec!["queries", "search", "total"]
            }
            "GET" if sdk == "get" => {
                let spec = spec.as_ref().expect("database reads declare their SDK contract");
                assert_eq!(spec["responses"][0]["model"], "database", "{at}");
                assert_eq!(spec["params"][0]["injections"][0], "dbForProject", "{at}");
                assert_eq!(spec.get("sdkAliases").is_some(), api == Api::Collections, "{at}");
                vec!["databaseId"]
            }
            "GET" if sdk == "getIndex" => {
                let spec = spec.as_ref().expect("index reads declare their SDK contract");
                assert_eq!(
                    spec["responses"][0]["model"],
                    if api == Api::Tables { "columnIndex" } else { "index" },
                    "{at}"
                );
                assert_eq!(spec["params"][2]["validator"], "Key", "{at}");
                assert_eq!(spec["params"][2]["injections"][0], "dbForProject", "{at}");
                vec!["databaseId", group, "key"]
            }
            "GET" if matches!(route.name(), "listCollections" | "listTables") => {
                let spec = spec.as_ref().expect("collection and table lists declare their SDK contract");
                assert_eq!(
                    spec["params"][1]["validator"],
                    if api == Api::Tables { "Tables" } else { "Collections" },
                    "{at}"
                );
                vec!["databaseId", "queries", "search", "total"]
            }
            "GET" if matches!(route.name(), "getCollection" | "getTable") => {
                let spec = spec.as_ref().expect("collection and table reads declare their SDK contract");
                assert_eq!(
                    spec["responses"][0]["model"],
                    if api == Api::Tables { "table" } else { "collection" },
                    "{at}"
                );
                assert_eq!(spec["params"][1]["injections"][0], "dbForProject", "{at}");
                vec!["databaseId", group]
            }
            "GET" if matches!(sdk, "listAttributes" | "listColumns" | "listIndexes") => {
                let spec = spec.as_ref().expect("nested lists declare their SDK contract");
                assert_eq!(spec["params"][2]["validator"], sdk.strip_prefix("list").unwrap(), "{at}");
                vec!["databaseId", group, "queries", "total"]
            }
            "GET" if matches!(sdk, "getAttribute" | "getColumn") => {
                let spec = spec.as_ref().expect("attribute and column reads declare their SDK contract");
                let models = spec["responses"][0]["model"].as_array().unwrap();
                assert_eq!(models.len(), 18, "{at}");
                assert_eq!(models[0], if api == Api::Tables { "columnBoolean" } else { "attributeBoolean" }, "{at}");
                assert_eq!(spec["params"][2]["default"], "", "{at}");
                assert_eq!(spec["params"][2]["validator"], "Key", "{at}");
                vec!["databaseId", group, "key"]
            }
            "GET" | "POST" if route.name().starts_with("list") || sdk == "createQuery" => {
                let spec = spec.as_ref().expect("document and row lists declare SDK contracts");
                let fields = spec["params"].as_array().unwrap();
                assert_eq!(fields[2]["max"], if sdk == "createQuery" { 0 } else { 4096 }, "{at}");
                assert_eq!(fields[2]["arrayMax"], 100, "{at}");
                if product {
                    assert_eq!(fields[3]["validator"], "UID", "{at}");
                    assert_eq!(fields[3]["optional"], true, "{at}");
                    assert!(fields[3].get("injections").is_none(), "{at}");
                } else {
                    assert_eq!(fields[3]["nullable"], true, "{at}");
                }
                assert_eq!(fields[4]["default"], true, "{at}");
                assert_eq!(fields[5]["max"], 86_400, "{at}");
                assert_eq!(
                    spec["responses"][0]["model"],
                    if api == Api::Tables { "rowList" } else { "documentList" },
                    "{at}"
                );
                fields.iter().map(|field| field["name"].as_str().unwrap()).collect()
            }
            "GET" => {
                let spec = spec.as_ref().expect("single document and row reads declare SDK contracts");
                let fields = spec["params"].as_array().unwrap();
                for index in [0, 1, 2, 4] {
                    assert_eq!(fields[index]["injections"][0], "dbForProject", "{at}");
                }
                assert_eq!(fields[3]["max"], 4096, "{at}");
                assert_eq!(fields[3]["arrayMax"], 100, "{at}");
                assert_eq!(fields[4]["nullable"], true, "{at}");
                assert_eq!(spec["responses"][0]["model"], if api == Api::Tables { "row" } else { "document" }, "{at}");
                fields.iter().map(|field| field["name"].as_str().unwrap()).collect()
            }
            "POST" => {
                let spec = spec.as_ref().expect("single and bulk creates declare SDK contracts");
                let fields = spec["params"].as_array().unwrap();
                let methods = spec["sdkMethods"].as_array().unwrap();
                assert_eq!(methods.len(), 2, "{at}");
                assert_eq!(methods[0]["sdk"], sdk, "{at}");
                assert_eq!(methods[1]["sdk"], format!("{sdk}s"), "{at}");
                if api == Api::Collections {
                    assert_eq!(methods[0]["deprecated"]["replaceWith"], "tablesDB.createRow", "{at}");
                    assert_eq!(methods[1]["deprecated"]["replaceWith"], "tablesDB.createRows", "{at}");
                }
                assert_eq!(fields[5]["injections"][0], "plan", "{at}");
                fields.iter().map(|field| field["name"].as_str().unwrap()).collect()
            }
            "PATCH" if route.name().starts_with("increment") || route.name().starts_with("decrement") => {
                let field = if api == Api::Collections { "attribute" } else { "column" };
                let limit = if route.name().starts_with("increment") { "max" } else { "min" };
                let spec = spec.as_ref().expect("numeric writes declare SDK contracts");
                let fields = spec["params"].as_array().unwrap();
                for index in [0, 1, 2, 3, 6] {
                    assert_eq!(fields[index]["injections"][0], "dbForProject", "{at}");
                }
                assert_eq!(fields[3]["name"], field, "{at}");
                assert_eq!(fields[4]["default"], 1, "{at}");
                assert_eq!(fields[5]["name"], limit, "{at}");
                assert_eq!(fields[5]["nullable"], true, "{at}");
                assert_eq!(fields[5]["example"], if limit == "max" { "100" } else { "0" }, "{at}");
                assert_eq!(fields[6]["nullable"], true, "{at}");
                fields.iter().map(|field| field["name"].as_str().unwrap()).collect()
            }
            "PATCH" | "PUT" => {
                let spec = spec.as_ref().expect("single updates and upserts declare SDK contracts");
                let fields = spec["params"].as_array().unwrap();
                let upsert = route.method().as_str() == "PUT";
                let custom = upsert && api == Api::Collections;
                assert_eq!(fields[2]["validator"], if custom { "CustomId" } else { "UID" }, "{at}");
                assert_eq!(fields[4]["nullable"], true, "{at}");
                assert_eq!(fields[5]["nullable"], true, "{at}");
                assert_eq!(spec["responses"][0]["code"], if upsert { 201 } else { 200 }, "{at}");
                fields.iter().map(|field| field["name"].as_str().unwrap()).collect()
            }
            "DELETE" => {
                let spec = spec.as_ref().expect("single deletes declare SDK contracts");
                assert_eq!(spec["contentType"], "", "{at}");
                let fields = spec["params"].as_array().unwrap();
                assert_eq!(fields[3]["nullable"], true, "{at}");
                assert_eq!(spec["responses"][0]["code"], 204, "{at}");
                assert_eq!(spec["responses"][0]["model"], "none", "{at}");
                fields.iter().map(|field| field["name"].as_str().unwrap()).collect()
            }
            _ => panic!("unexpected document operation {at}"),
        };
        assert_eq!(action.params, params, "{at}");
    }
}

/// Every Databases and TablesDB route PHP serves that this module does not, so a reviewer
/// sees what is left and a new PHP route is noticed.
#[test]
fn the_routes_left_on_php_are_known() {
    let mut php = Vec::new();
    actions(&root().join("src/Appwrite/Platform/Modules/Databases/Http"), &mut php);
    let served: Vec<String> = Databases
        .routes()
        .iter()
        .filter(|r| r.is_rust())
        .map(|r| format!("{} {}", r.method().as_str(), r.path()))
        .collect();
    let reads = php
        .iter()
        .filter(|(path, action)| {
            action.method == "GET"
                && (path.starts_with("/v1/databases/") || path.starts_with("/v1/tablesdb/"))
                && (path.contains("/documents") || path.contains("/rows"))
                && !path.contains("/logs")
                && !served.contains(&format!("GET {path}"))
        })
        .map(|(path, _)| path.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(reads.into_iter().collect::<Vec<_>>(), Vec::<&str>::new());
}
