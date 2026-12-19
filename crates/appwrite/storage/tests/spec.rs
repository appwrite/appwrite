//! Each route the module serves against the PHP action that serves it today
//! (`src/Appwrite/Platform/Modules/Storage/Http`): method and path, name,
//! scopes, groups, the `resourceType` and `usage.resource` labels and the params in declaration
//! order; and the attributes the lists' `queries` take
//! (`Queries\Buckets`, `Queries\Files`).

use std::path::{Path, PathBuf};

use appwrite_core::database::collections::{BUCKETS, FILES, Schema};
use appwrite_core::platform::Module;
use appwrite_storage::Storage;

/// A PHP action, as its source declares it.
#[derive(Debug)]
struct Action {
    file: PathBuf,
    method: String,
    name: String,
    namespace: String,
    sdk_name: String,
    scopes: Vec<String>,
    groups: Vec<String>,
    resource_type: Option<String>,
    usage_resource: String,
    params: Vec<String>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The quoted strings after each `marker`.
fn quoted(source: &str, marker: &str) -> Vec<String> {
    source.split(marker).skip(1).filter_map(|rest| rest.split_once('\'').map(|(value, _)| value.to_owned())).collect()
}

/// The values of a label: `'a'` or a constant.
fn label(source: &str, name: &str) -> Vec<String> {
    let marker = format!("->label('{name}', ");
    let Some((_, rest)) = source.split_once(&marker) else { return Vec::new() };
    let value = rest.split_once(')').unwrap().0;
    value.split(',').map(|item| item.trim().trim_matches('\'').to_owned()).filter(|item| !item.is_empty()).collect()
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
            .split_once("setHttpMethod(Action::HTTP_REQUEST_METHOD_")
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(method, _)| method.to_owned())
            .unwrap_or_default();
        let name = source
            .split_once("function getName()")
            .and_then(|(_, rest)| quoted(rest, "return '").into_iter().next())
            .unwrap_or_default();
        let sdk = source.split_once("new Method(").map(|(_, rest)| rest).unwrap_or_default();
        let groups = source
            .split_once("->groups([")
            .map(|(_, rest)| rest.split_once("])").unwrap().0)
            .map(|groups| groups.split(',').map(|g| g.trim().trim_matches('\'').to_owned()).collect())
            .unwrap_or_default();
        let action = Action {
            file: path.clone(),
            method,
            name,
            namespace: quoted(sdk, "namespace: '").into_iter().next().unwrap_or_default(),
            sdk_name: quoted(sdk, "name: '").into_iter().next().unwrap_or_default(),
            scopes: label(&source, "scope"),
            groups,
            resource_type: label(&source, "resourceType").into_iter().next(),
            usage_resource: label(&source, "usage.resource").into_iter().next().unwrap_or_default(),
            params: quoted(&source, "->param('"),
        };
        found.push((http_path, action));
    }
}

fn php_actions() -> Vec<(String, Action)> {
    let mut php = Vec::new();
    actions(&root().join("src/Appwrite/Platform/Modules/Storage/Http"), &mut php);
    php
}

#[test]
fn every_route_is_its_php_action() {
    let php = php_actions();
    for route in Storage.routes() {
        let matches: Vec<&Action> = php
            .iter()
            .filter(|(path, action)| path == route.path() && action.method == route.method().as_str())
            .map(|(_, a)| a)
            .collect();
        let [action] = matches[..] else { panic!("{}: {} PHP actions", route.path(), matches.len()) };
        let at = action.file.display();
        assert_eq!(action.name, route.name(), "{at}");
        assert_eq!(action.sdk_name, route.sdk_method(), "{at}");
        assert_eq!(action.namespace, route.namespace(), "{at}");
        assert_eq!(action.scopes, route.scopes(), "{at}");
        let groups: Vec<String> = route.groups().iter().map(|g| format!("{g:?}").to_lowercase()).collect();
        assert_eq!(action.groups, groups, "{at}");
        assert_eq!(action.resource_type.as_deref(), Some("RESOURCE_TYPE_BUCKETS"), "{at}");
        assert_eq!(route.labels().resource_type, Some("buckets"), "{at}");
        assert_eq!(action.usage_resource, route.labels().usage_resource, "{at}");
        let params: &[&str] = match route.name() {
            "createBucket" => &[
                "bucketId",
                "name",
                "permissions",
                "fileSecurity",
                "enabled",
                "maximumFileSize",
                "allowedFileExtensions",
                "compression",
                "encryption",
                "antivirus",
                "transformations",
                "description",
                "stripMetadata",
            ],
            "getBucket" => &["bucketId"],
            "listBuckets" => &["queries", "search", "total"],
            "updateBucket" => &[
                "bucketId",
                "name",
                "permissions",
                "fileSecurity",
                "enabled",
                "maximumFileSize",
                "allowedFileExtensions",
                "compression",
                "encryption",
                "antivirus",
                "transformations",
                "description",
                "stripMetadata",
            ],
            "deleteBucket" => &["bucketId"],
            "createFile" => &["bucketId", "fileId", "file", "permissions", "folder"],
            "getFile" => &["bucketId", "fileId"],
            "listFiles" => &["bucketId", "queries", "search", "total"],
            "updateFile" => &["bucketId", "fileId", "name", "permissions"],
            "deleteFile" => &["bucketId", "fileId"],
            "getFileDownload" | "getFileView" => &["bucketId", "fileId", "token"],
            "getFilePreview" => &[
                "bucketId",
                "fileId",
                "width",
                "height",
                "gravity",
                "quality",
                "borderWidth",
                "borderColor",
                "borderRadius",
                "opacity",
                "rotation",
                "background",
                "output",
                "token",
            ],
            other => panic!("{other}"),
        };
        assert_eq!(action.params, params, "{at}");
    }
}

/// Every Storage route PHP serves that this module does not, so a reviewer
/// sees what is left and a new PHP route is noticed.
#[test]
fn the_routes_left_on_php_are_known() {
    let served: Vec<String> =
        Storage.routes().iter().map(|r| format!("{} {}", r.method().as_str(), r.path())).collect();
    let left: std::collections::BTreeSet<String> = php_actions()
        .into_iter()
        .map(|(path, action)| format!("{} {path}", action.method))
        .filter(|route| !served.contains(route))
        .collect();
    let expected = ["GET /v1/storage/buckets/:bucketId/files/:fileId/push"];
    assert_eq!(left.iter().map(String::as_str).collect::<Vec<_>>(), expected);
}

/// `ALLOWED_ATTRIBUTES` of a `Queries\*` validator.
fn allowed(class: &str) -> Vec<String> {
    let path = root().join(format!("src/Appwrite/Utopia/Database/Validator/Queries/{class}.php"));
    let source = std::fs::read_to_string(path).unwrap();
    let list = source.split_once("ALLOWED_ATTRIBUTES = [").unwrap().1.split_once("];").unwrap().0;
    list.split('\'').skip(1).step_by(2).map(str::to_owned).collect()
}

fn keys(schema: &Schema) -> Vec<String> {
    schema.attributes.iter().map(|(key, _, _)| (*key).to_owned()).collect()
}

#[test]
fn the_lists_take_the_php_query_attributes() {
    assert_eq!(keys(&BUCKETS), allowed("Buckets"));
    assert_eq!(keys(&FILES), allowed("Files"));
}
