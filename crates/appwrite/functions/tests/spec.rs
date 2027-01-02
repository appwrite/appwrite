//! Each route the module serves against the PHP action that serves it today
//! (`src/Appwrite/Platform/Modules/Functions/Http`): method and path, SDK name, scopes, groups,
//! the `resourceType` and `usage.resource` labels, and the params in declaration order.

use std::path::{Path, PathBuf};

use appwrite_core::platform::Module;
use appwrite_functions::Functions;

fn php(file: &str) -> String {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite/Platform/Modules/Functions/Http").join(file);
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
            "Functions/Create.php",
            vec![
                "functionId",
                "name",
                "runtime",
                "execute",
                "events",
                "schedule",
                "timeout",
                "enabled",
                "logging",
                "entrypoint",
                "commands",
                "scopes",
                "installationId",
                "providerRepositoryId",
                "providerBranch",
                "providerSilentMode",
                "providerRootDirectory",
                "providerBranches",
                "providerPaths",
                "buildSpecification",
                "runtimeSpecification",
                "templateRepository",
                "templateOwner",
                "templateRootDirectory",
                "templateVersion",
                "deploymentRetention",
                "interval",
                "description",
                "providerComments",
                "providerDeployments",
                "providerStatuses",
                "framework",
            ],
        ),
        ("Functions/Get.php", vec!["functionId"]),
        (
            "Functions/Update.php",
            vec![
                "functionId",
                "name",
                "runtime",
                "execute",
                "events",
                "schedule",
                "timeout",
                "enabled",
                "logging",
                "entrypoint",
                "commands",
                "scopes",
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
                "interval",
                "description",
                "providerComments",
                "providerDeployments",
                "providerStatuses",
                "framework",
            ],
        ),
        ("Functions/XList.php", vec!["queries", "search", "total"]),
        ("Functions/Delete.php", vec!["functionId"]),
        ("Runtimes/XList.php", vec!["total", "queries"]),
        ("Frameworks/XList.php", vec!["queries", "total"]),
        ("Specifications/XList.php", vec!["type", "total"]),
        ("Deployments/Create.php", vec!["functionId", "entrypoint", "commands", "code", "activate"]),
        ("Deployments/Get.php", vec!["functionId", "deploymentId"]),
        ("Functions/Deployment/Update.php", vec!["functionId", "deploymentId"]),
        ("Deployments/XList.php", vec!["functionId", "queries", "search", "total"]),
        ("Deployments/Delete.php", vec!["functionId", "deploymentId"]),
        (
            "Deployments/Template/Create.php",
            vec!["functionId", "repository", "owner", "rootDirectory", "type", "reference", "activate"],
        ),
        ("Deployments/Vcs/Create.php", vec!["functionId", "type", "reference", "activate"]),
        ("Deployments/Download/Get.php", vec!["functionId", "deploymentId", "type", "token"]),
        ("Deployments/Duplicate/Create.php", vec!["functionId", "deploymentId", "buildId"]),
        ("Deployments/Status/Update.php", vec!["functionId", "deploymentId"]),
        ("Jobs/Event/Create.php", vec![]),
        ("Executions/Create.php", vec!["functionId", "body", "async", "path", "method", "headers", "scheduledAt"]),
        ("Executions/Get.php", vec!["functionId", "executionId"]),
        ("Executions/XList.php", vec!["functionId", "queries", "total"]),
        ("Executions/Delete.php", vec!["functionId", "executionId"]),
        ("Variables/Create.php", vec!["functionId", "variableId", "key", "value", "secret", "description"]),
        ("Variables/Get.php", vec!["functionId", "variableId"]),
        ("Variables/XList.php", vec!["functionId", "queries", "total"]),
        ("Variables/Update.php", vec!["functionId", "variableId", "key", "value", "secret", "description"]),
        ("Variables/Delete.php", vec!["functionId", "variableId"]),
        ("Templates/Get.php", vec!["templateId"]),
        ("Templates/XList.php", vec!["queries", "total"]),
    ];
    let routes = Functions.routes();
    assert_eq!(routes.len(), files.len());
    for (route, (file, params)) in routes.iter().zip(files) {
        let source = php(file);
        assert_eq!(quoted(&source, "->setHttpPath('"), [route.path()], "{file}");
        assert!(
            source.contains(&format!("setHttpMethod(Action::HTTP_REQUEST_METHOD_{})", route.method().as_str()))
                || source.contains("setHttpMethod(self::HTTP_REQUEST_METHOD_GET)"),
            "{file}"
        );
        let name = source.split_once("function getName()").map(|(_, rest)| quoted(rest, "return '")[0].clone());
        assert_eq!(name.as_deref(), Some(route.name()), "{file}");
        let sdk = source.split_once("new Method(").map(|(_, rest)| quoted(rest, "name: '")[0].clone());
        assert_eq!(sdk.as_deref().unwrap_or_default(), route.sdk_method(), "{file}");
        assert_eq!(label(&source, "scope"), route.scopes(), "{file}");
        if route.name() == "createJobEvent" {
            assert!(label(&source, "resourceType").is_empty(), "{file}");
            assert!(route.labels().resource_type.is_none(), "{file}");
        } else {
            assert_eq!(label(&source, "resourceType"), ["RESOURCE_TYPE_FUNCTIONS"], "{file}");
        }
        let usage = label(&source, "usage.resource").into_iter().next().unwrap_or_default();
        assert_eq!(usage, route.labels().usage_resource, "{file}");
        let groups = if route.groups().len() == 1 { "['api']" } else { "['api', 'functions']" };
        assert!(source.contains(&format!("->groups({groups})")), "{file}");
        assert_eq!(quoted(&source, "->param('"), params, "{file}");
        if !route.is_rust() {
            assert_eq!(quoted(&source, "->httpAlias('"), route.aliases(), "{file}");
            assert_eq!(route.event(), label(&source, "event").first().map(String::as_str), "{file}");
            if route.name() == "createJobEvent" {
                assert!(route.is_ready() && route.audit().is_none(), "{file}");
                assert!(label(&source, "audits.event").is_empty(), "{file}");
            } else if route.method().as_str() == "GET" {
                assert!(route.audit().is_none());
            } else {
                let audit = route.audit().expect("writes are audited");
                assert_eq!(label(&source, "audits.event"), [audit.event], "{file}");
                assert_eq!(label(&source, "audits.resource"), [audit.resource], "{file}");
            }
        }
        if route.name() == "createJobEvent" {
            assert!(route.spec().is_none(), "{file}");
            continue;
        }
        let read_model = match route.name() {
            "getExecution" => Some("execution"),
            "listExecutions" => Some("executionList"),
            "getFunction" => Some("function"),
            "listFunctions" => Some("functionList"),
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
