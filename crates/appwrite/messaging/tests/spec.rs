//! Each route the module serves against the PHP action that serves it today
//! (`src/Appwrite/Platform/Modules/Messaging/Http`): method and path, name, SDK method, scopes,
//! groups, the `resourceType` label, no `usage.resource`, and the params in declaration order
//! with their validators.

use std::path::{Path, PathBuf};

use appwrite_core::platform::Module;
use appwrite_messaging::Messaging;

fn php(file: &str) -> String {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite/Platform/Modules/Messaging/Http").join(file);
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

/// Each `->param(...)`'s name and validator, as `name: Validator(args)`.
fn params(source: &str) -> Vec<String> {
    source
        .split("->param('")
        .skip(1)
        .map(|rest| {
            let (name, rest) = rest.split_once("', ").unwrap();
            let (_, rest) = rest.split_once(", ").unwrap();
            let validator = rest.split_once("new ").unwrap().1;
            // The validator ends where the description starts.
            let validator = validator.split_once("), '").unwrap().0;
            format!("{name}: {validator})")
        })
        .collect()
}

#[test]
fn every_route_is_its_php_action() {
    const UID: &str = "UID($dbForProject->getMaxUidLength())";
    let files = [
        (
            "Providers/XList.php",
            "RESOURCE_TYPE_PROVIDERS",
            vec!["queries: Providers()", "search: Text(256)", "total: Boolean(true)"],
        ),
        ("Providers/Get.php", "RESOURCE_TYPE_PROVIDERS", vec!["providerId: UID"]),
        (
            "Topics/XList.php",
            "RESOURCE_TYPE_TOPICS",
            vec!["queries: Topics()", "search: Text(256)", "total: Boolean(true)"],
        ),
        ("Topics/Get.php", "RESOURCE_TYPE_TOPICS", vec!["topicId: UID"]),
        (
            "Topics/Subscribers/XList.php",
            "RESOURCE_TYPE_SUBSCRIBERS",
            vec!["topicId: UID", "queries: Subscribers()", "search: Text(256)", "total: Boolean(true)"],
        ),
        ("Topics/Subscribers/Get.php", "RESOURCE_TYPE_SUBSCRIBERS", vec!["topicId: UID", "subscriberId: UID"]),
        (
            "Messages/XList.php",
            "RESOURCE_TYPE_MESSAGES",
            vec!["queries: Messages()", "search: Text(256)", "total: Boolean(true)"],
        ),
        (
            "Messages/Targets/XList.php",
            "RESOURCE_TYPE_MESSAGES",
            vec!["messageId: UID", "queries: Targets()", "total: Boolean(true)"],
        ),
        ("Messages/Get.php", "RESOURCE_TYPE_MESSAGES", vec!["messageId: UID"]),
    ];
    let routes = Messaging.routes();
    assert_eq!(routes.len(), files.len());
    for (route, (file, resource, expected)) in routes.iter().zip(files) {
        let source = php(file);
        assert_eq!(quoted(&source, "->setHttpPath('"), [route.path], "{file}");
        assert!(source.contains("setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)"), "{file}");
        assert_eq!(route.method.as_str(), "GET", "{file}");
        let name = source.split_once("function getName()").map(|(_, rest)| quoted(rest, "return '")[0].clone());
        assert_eq!(name.as_deref(), Some(route.name), "{file}");
        let sdk = source.split_once("new Method(").map(|(_, rest)| quoted(rest, "name: '")[0].clone());
        assert_eq!(sdk.as_deref(), Some(route.sdk_method), "{file}");
        assert_eq!(quoted(&source, "namespace: '"), [route.namespace], "{file}");
        assert_eq!(label(&source, "scope"), route.scopes, "{file}");
        assert_eq!(label(&source, "resourceType"), [resource], "{file}");
        assert_eq!(
            route.labels.resource_type.map(|kind| format!("RESOURCE_TYPE_{}", kind.to_uppercase())).as_deref(),
            Some(resource),
            "{file}"
        );
        assert!(label(&source, "usage.resource").is_empty() && route.labels.usage_resource.is_empty(), "{file}");
        assert!(source.contains("->groups(['api', 'messaging'])"), "{file}");
        let expected: Vec<String> = expected.iter().map(|param| param.replace(": UID", &format!(": {UID}"))).collect();
        assert_eq!(params(&source), expected, "{file}");
    }
}
