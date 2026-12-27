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
        (
            "Sites/Create.php",
            vec![
                "siteId",
                "name",
                "framework",
                "enabled",
                "logging",
                "timeout",
                "installCommand",
                "buildCommand",
                "startCommand",
                "outputDirectory",
                "buildRuntime",
                "adapter",
                "installationId",
                "fallbackFile",
                "providerRepositoryId",
                "providerBranch",
                "providerSilentMode",
                "providerRootDirectory",
                "providerBranches",
                "providerPaths",
                "buildSpecification",
                "runtimeSpecification",
                "deploymentRetention",
                "scopes",
                "description",
                "providerComments",
                "providerDeployments",
                "providerStatuses",
            ],
        ),
        ("Sites/Get.php", vec!["siteId"]),
        ("Sites/XList.php", vec!["queries", "search", "total"]),
        (
            "Sites/Update.php",
            vec![
                "siteId",
                "name",
                "framework",
                "enabled",
                "logging",
                "timeout",
                "installCommand",
                "buildCommand",
                "startCommand",
                "outputDirectory",
                "buildRuntime",
                "adapter",
                "fallbackFile",
                "installationId",
                "providerRepositoryId",
                "providerBranch",
                "providerSilentMode",
                "providerRootDirectory",
                "providerBranches",
                "providerPaths",
                "buildSpecification",
                "runtimeSpecification",
                "deploymentRetention",
                "scopes",
                "description",
                "providerComments",
                "providerDeployments",
                "providerStatuses",
            ],
        ),
        ("Sites/Delete.php", vec!["siteId"]),
        ("Frameworks/XList.php", vec!["total", "queries"]),
        ("Runtimes/XList.php", vec!["total", "queries"]),
        (
            "Deployments/Create.php",
            vec!["siteId", "installCommand", "buildCommand", "outputDirectory", "code", "activate"],
        ),
        (
            "Deployments/Template/Create.php",
            vec!["siteId", "repository", "owner", "rootDirectory", "type", "reference", "activate"],
        ),
        ("Deployments/Vcs/Create.php", vec!["siteId", "type", "reference", "activate"]),
        ("Deployments/Get.php", vec!["siteId", "deploymentId"]),
        ("Deployments/XList.php", vec!["siteId", "queries", "search", "total"]),
        ("Sites/Deployment/Update.php", vec!["siteId", "deploymentId"]),
        ("Deployments/Delete.php", vec!["siteId", "deploymentId"]),
        ("Deployments/Download/Get.php", vec!["siteId", "deploymentId", "type", "token"]),
        ("Deployments/Duplicate/Create.php", vec!["siteId", "deploymentId"]),
        ("Deployments/Status/Update.php", vec!["siteId", "deploymentId"]),
        ("Logs/Get.php", vec!["siteId", "logId"]),
        ("Logs/XList.php", vec!["siteId", "queries", "total"]),
        ("Logs/Delete.php", vec!["siteId", "logId"]),
        ("Variables/Create.php", vec!["siteId", "variableId", "key", "value", "secret", "description"]),
        ("Variables/Get.php", vec!["siteId", "variableId"]),
        ("Variables/XList.php", vec!["siteId", "queries", "total"]),
        ("Variables/Update.php", vec!["siteId", "variableId", "key", "value", "secret", "description"]),
        ("Variables/Delete.php", vec!["siteId", "variableId"]),
        ("Templates/XList.php", vec!["queries", "total"]),
        ("Templates/Get.php", vec!["templateId"]),
        ("Specifications/XList.php", vec!["type", "total"]),
    ];
    let routes = Sites.routes();
    assert_eq!(routes.len(), files.len());
    for (route, (file, params)) in routes.iter().zip(files) {
        let source = php(file);
        assert_eq!(quoted(&source, "->setHttpPath('"), [route.path()], "{file}");
        assert!(
            source.contains(&format!("setHttpMethod(Action::HTTP_REQUEST_METHOD_{})", route.method().as_str())),
            "{file}"
        );
        let name = source.split_once("function getName()").map(|(_, rest)| quoted(rest, "return '")[0].clone());
        assert_eq!(name.as_deref(), Some(route.name()), "{file}");
        let sdk = source.split_once("new Method(").map(|(_, rest)| quoted(rest, "name: '")[0].clone());
        assert_eq!(sdk.as_deref(), Some(route.sdk_method()), "{file}");
        assert_eq!(label(&source, "scope"), route.scopes(), "{file}");
        let resource = route.labels().resource_type.map(|name| format!("RESOURCE_TYPE_{}", name.to_uppercase()));
        assert_eq!(label(&source, "resourceType"), resource.as_slice(), "{file}");
        let usage = label(&source, "usage.resource").into_iter().next().unwrap_or_default();
        assert_eq!(usage, route.labels().usage_resource, "{file}");
        let groups = if route.groups().len() == 1 { "['api']" } else { "['api', 'sites']" };
        assert!(source.contains(&format!("->groups({groups})")), "{file}");
        assert_eq!(quoted(&source, "->param('"), params, "{file}");
        if !route.is_rust() {
            assert_eq!(quoted(&source, "->httpAlias('"), route.aliases(), "{file}");
            assert_eq!(route.event(), label(&source, "event").first().map(String::as_str), "{file}");
            if route.method().as_str() == "GET" {
                assert!(route.audit().is_none());
            } else {
                let audit = route.audit().expect("writes are audited");
                assert_eq!(label(&source, "audits.event"), [audit.event], "{file}");
                assert_eq!(label(&source, "audits.resource"), [audit.resource], "{file}");
            }
        }
        let read_model = match route.name() {
            "getLog" => Some("execution"),
            "listLogs" => Some("executionList"),
            "getSite" => Some("site"),
            "listSites" => Some("siteList"),
            "listVariables" => Some("variableList"),
            "getVariable" => Some("variable"),
            "listDeployments" => Some("deploymentList"),
            "getDeployment" => Some("deployment"),
            _ => None,
        };
        if let Some(model) = read_model {
            assert!(route.is_rust(), "{file}");
            let spec = route.spec().expect("typed SDK read");
            assert_eq!(spec["responses"][0]["code"], 200);
            assert_eq!(spec["responses"][0]["model"], model);
        }
        if !route.is_rust() || read_model.is_some() {
            let spec = route.spec().unwrap();
            let fields = spec["params"].as_array().unwrap();
            assert_eq!(fields.len(), params.len(), "{file}");
            for (field, name) in fields.iter().zip(params) {
                assert_eq!(field["name"], name, "{file}");
                if name == "templateId" {
                    assert_eq!(field["max"], 128, "{file}");
                } else if matches!(name, "installationId" | "providerRepositoryId") {
                    assert_eq!(field["validator"], "Text", "{file}");
                } else if name.ends_with("Id") {
                    assert_eq!(field["injections"][0], "dbForProject", "{file}");
                }
            }
        }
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
