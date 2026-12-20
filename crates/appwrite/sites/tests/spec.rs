//! Each route the module serves against the PHP action that serves it today
//! (`src/Appwrite/Platform/Modules/Sites/Http`): method and path, SDK name, scopes, groups, the
//! `resourceType` and `usage.resource` labels, and the params in declaration order.

use std::path::{Path, PathBuf};

use appwrite_core::platform::Module;
use appwrite_sites::Sites;

fn php(file: &str) -> String {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite/Platform/Modules/Sites/Http").join(file);
    std::fs::read_to_string(path).unwrap()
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

#[test]
fn every_route_is_its_php_action() {
    let files = [
        ("Sites/Get.php", vec!["siteId"]),
        ("Sites/XList.php", vec!["queries", "search", "total"]),
        ("Deployments/Get.php", vec!["siteId", "deploymentId"]),
        ("Deployments/XList.php", vec!["siteId", "queries", "search", "total"]),
        ("Logs/Get.php", vec!["siteId", "logId"]),
        ("Logs/XList.php", vec!["siteId", "queries", "total"]),
        ("Variables/Get.php", vec!["siteId", "variableId"]),
        ("Variables/XList.php", vec!["siteId", "queries", "total"]),
    ];
    let routes = Sites.routes();
    assert_eq!(routes.len(), files.len());
    for (route, (file, params)) in routes.iter().zip(files) {
        let source = php(file);
        assert_eq!(quoted(&source, "->setHttpPath('"), [route.path()], "{file}");
        assert!(source.contains("setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)"), "{file}");
        let name = source.split_once("function getName()").map(|(_, rest)| quoted(rest, "return '")[0].clone());
        assert_eq!(name.as_deref(), Some(route.name()), "{file}");
        let sdk = source.split_once("new Method(").map(|(_, rest)| quoted(rest, "name: '")[0].clone());
        assert_eq!(sdk.as_deref(), Some(route.sdk_method()), "{file}");
        assert_eq!(label(&source, "scope"), route.scopes(), "{file}");
        assert_eq!(label(&source, "resourceType"), ["RESOURCE_TYPE_SITES"], "{file}");
        let usage = label(&source, "usage.resource").into_iter().next().unwrap_or_default();
        assert_eq!(usage, route.labels().usage_resource, "{file}");
        assert!(source.contains("->groups(['api', 'sites'])"), "{file}");
        assert_eq!(quoted(&source, "->param('"), params, "{file}");
    }
}

/// Each `queries` param's validator is the one the port validates with.
#[test]
fn every_list_validates_its_php_queries() {
    for (file, validator) in [
        ("Sites/XList.php", "new Sites()"),
        ("Deployments/XList.php", "new Deployments()"),
        ("Logs/XList.php", "new Logs()"),
        ("Variables/XList.php", "new Variables()"),
    ] {
        assert!(php(file).contains(&format!("->param('queries', [], {validator},")), "{file}");
    }
}
