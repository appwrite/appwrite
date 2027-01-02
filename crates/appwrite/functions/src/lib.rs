//! The Functions service (`src/Appwrite/Platform/Modules/Functions`).
//!
//! Its reads of stored documents: the functions and a function, a function's deployments and a
//! deployment, its executions and an execution, its variables and a variable. Every route keeps
//! the PHP contract: path, parameters and validators (in declaration order), groups, scopes,
//! labels, status codes, errors and response models, through the client's response format.
//! Executions are read from the executions store ([`appwrite_compute::executions`]), as PHP reads
//! them.
//!
//! Immediate JSON executions run on the executor or queue work when async is true.
//! Scheduled and multipart executions stay on PHP. Unsupported requests name a reason from [`unported::Unported`].
#![forbid(unsafe_code)]

use appwrite_core::platform::{Group, Labels, Module, Route};
#[cfg(test)]
use utopia_http::Method;

/// The Functions module.
pub struct Functions;

const GROUPS: &[Group] = &[Group::Api, Group::Functions];
const READ: &[&str] = &["functions.read"];
const EXECUTIONS_WRITE: &[&str] = &["executions.write", "execution.write"];
const EXECUTIONS_READ: &[&str] = &["executions.read", "execution.read"];

/// `resourceType` = `RESOURCE_TYPE_FUNCTIONS`.
const LABELS: Labels = Labels { resource_type: Some("functions"), ..Labels::NONE };

mod http;
/// The response models, which Sites shares.
pub mod unported;

impl Module for Functions {
    fn name(&self) -> &'static str {
        "functions"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Modules/Functions/Services/Http.php`: the actions, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Functions.routes();
        let routes: Vec<(&str, &str, &str, &str)> = routes
            .iter()
            .map(|route| (route.method().as_str(), route.path(), route.name(), route.sdk_method()))
            .collect();
        let expected = [
            ("POST", "/v1/functions", "createFunction", "create"),
            ("GET", "/v1/functions/:functionId", "getFunction", "get"),
            ("PUT", "/v1/functions/:functionId", "updateFunction", "update"),
            ("GET", "/v1/functions", "listFunctions", "list"),
            ("DELETE", "/v1/functions/:functionId", "deleteFunction", "delete"),
            ("GET", "/v1/functions/runtimes", "listRuntimes", "listRuntimes"),
            ("GET", "/v1/functions/frameworks", "listFunctionFrameworks", "listFrameworks"),
            ("GET", "/v1/functions/specifications", "listSpecifications", "listSpecifications"),
            ("POST", "/v1/functions/:functionId/deployments", "createDeployment", "createDeployment"),
            ("GET", "/v1/functions/:functionId/deployments/:deploymentId", "getDeployment", "getDeployment"),
            ("PATCH", "/v1/functions/:functionId/deployment", "updateFunctionDeployment", "updateFunctionDeployment"),
            ("GET", "/v1/functions/:functionId/deployments", "listDeployments", "listDeployments"),
            ("DELETE", "/v1/functions/:functionId/deployments/:deploymentId", "deleteDeployment", "deleteDeployment"),
            (
                "POST",
                "/v1/functions/:functionId/deployments/template",
                "createTemplateDeployment",
                "createTemplateDeployment",
            ),
            ("POST", "/v1/functions/:functionId/deployments/vcs", "createVcsDeployment", "createVcsDeployment"),
            (
                "GET",
                "/v1/functions/:functionId/deployments/:deploymentId/download",
                "getDeploymentDownload",
                "getDeploymentDownload",
            ),
            (
                "POST",
                "/v1/functions/:functionId/deployments/duplicate",
                "createDuplicateDeployment",
                "createDuplicateDeployment",
            ),
            (
                "PATCH",
                "/v1/functions/:functionId/deployments/:deploymentId/status",
                "updateDeploymentStatus",
                "updateDeploymentStatus",
            ),
            ("POST", "/v1/jobs/event", "createJobEvent", ""),
            ("POST", "/v1/functions/:functionId/executions", "createExecution", "createExecution"),
            ("GET", "/v1/functions/:functionId/executions/:executionId", "getExecution", "getExecution"),
            ("GET", "/v1/functions/:functionId/executions", "listExecutions", "listExecutions"),
            ("DELETE", "/v1/functions/:functionId/executions/:executionId", "deleteExecution", "deleteExecution"),
            ("POST", "/v1/functions/:functionId/variables", "createVariable", "createVariable"),
            ("GET", "/v1/functions/:functionId/variables/:variableId", "getVariable", "getVariable"),
            ("GET", "/v1/functions/:functionId/variables", "listVariables", "listVariables"),
            ("PUT", "/v1/functions/:functionId/variables/:variableId", "updateVariable", "updateVariable"),
            ("DELETE", "/v1/functions/:functionId/variables/:variableId", "deleteVariable", "deleteVariable"),
            ("GET", "/v1/functions/templates/:templateId", "getTemplate", "getTemplate"),
            ("GET", "/v1/functions/templates", "listTemplates", "listTemplates"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` group, acts on a function and each Rust read names no
    /// event, audit, alias, cache or abuse limit.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Functions.routes() {
            if route.name() == "createJobEvent" {
                assert!(route.is_ready());
                assert_eq!(route.groups(), &[Group::Api]);
                assert_eq!(route.scopes(), &["public"]);
                assert!(route.spec().is_none() && route.event().is_none() && route.audit().is_none());
                continue;
            }
            let groups: &[Group] = match route.name() {
                "listRuntimes" | "listFunctionFrameworks" | "listTemplates" => &[Group::Api],
                _ => GROUPS,
            };
            assert_eq!(route.groups(), groups, "{}", route.path());
            assert_eq!(route.namespace(), "functions", "{}", route.path());
            assert_eq!(route.labels().resource_type, Some("functions"), "{}", route.path());
            if route.name() == "createExecution" {
                assert_eq!(route.event(), Some("functions.[functionId].executions.[executionId].create"));
                assert!(route.labels().dry_run && route.labels().before_auth.is_some());
                assert_eq!(route.scopes(), EXECUTIONS_WRITE);
                let spec = route.spec().expect("createExecution SDK declaration");
                let params = spec["params"].as_array().unwrap();
                let names: Vec<_> = params.iter().map(|param| param["name"].as_str().unwrap()).collect();
                assert_eq!(names, ["functionId", "body", "async", "path", "method", "headers", "scheduledAt"]);
                assert_eq!(params[2]["default"], false);
                assert_eq!(spec["responses"][0]["model"], "execution");
                assert_eq!(spec["responses"][0]["code"], 201);
                continue;
            }
            if matches!(
                route.name(),
                "updateFunctionDeployment"
                    | "createDuplicateDeployment"
                    | "createTemplateDeployment"
                    | "createVcsDeployment"
                    | "updateDeploymentStatus"
            ) {
                assert_eq!(route.is_rust(), route.name() == "updateFunctionDeployment", "{}", route.path());
                let spec = route.spec().expect("deployment SDK contract");
                let (code, model) = match route.name() {
                    "updateFunctionDeployment" => (200, "function"),
                    "createDuplicateDeployment" | "createTemplateDeployment" | "createVcsDeployment" => {
                        (202, "deployment")
                    }
                    _ => (200, "deployment"),
                };
                assert_eq!(spec["responses"][0]["code"], code);
                assert_eq!(spec["responses"][0]["model"], model);
                continue;
            }
            if route.name() == "createDeployment" {
                assert!(!route.is_rust());
                let spec = route.spec().expect("deployment upload SDK contract");
                assert_eq!(spec["requestType"], "multipart/form-data");
                assert_eq!(spec["packaging"], true);
                assert_eq!(spec["responses"][0]["code"], 202);
                assert_eq!(spec["responses"][0]["model"], "deployment");
                let fields = spec["params"].as_array().unwrap();
                assert_eq!(fields[fields.len() - 2]["skipValidation"], true);
                assert_eq!(fields[0]["nullable"], true);
                assert!(fields.last().unwrap().get("optional").is_none());
                continue;
            }
            if route.method() == Method::GET && !route.is_rust() && route.name() != "getDeploymentDownload" {
                assert!(route.event().is_none() && route.audit().is_none());
                let spec = route.spec().expect("catalog SDK contract");
                assert_eq!(spec["responses"][0]["code"], 200);
                continue;
            }
            if route.name() == "getDeploymentDownload" {
                assert!(!route.is_rust());
                let spec = route.spec().expect("deployment download SDK contract");
                assert_eq!(spec["type"], "location");
                assert_eq!(spec["contentType"], "*/*");
                assert_eq!(spec["responses"][0]["code"], 200);
                assert_eq!(spec["responses"][0]["model"], "none");
                continue;
            }
            if matches!(route.name(), "createFunction" | "updateFunction") {
                assert!(route.is_rust(), "{}", route.path());
                let spec = route.spec().expect("configuration SDK contract");
                let create = route.method() == Method::POST;
                assert_eq!(spec["responses"][0]["code"], if create { 201 } else { 200 });
                assert_eq!(spec["responses"][0]["model"], "function");
                assert_eq!(spec["params"][0]["validator"], if create { "CustomId" } else { "UID" });
                continue;
            }
            if matches!(route.name(), "createVariable" | "updateVariable") {
                let spec = route.spec().expect("variable SDK contract");
                let create = route.method() == Method::POST;
                assert!(route.is_rust(), "{}", route.path());
                assert_eq!(spec["responses"][0]["code"], if create { 201 } else { 200 });
                assert_eq!(spec["responses"][0]["model"], "variable");
                assert_eq!(spec["params"][1]["validator"], if create { "CustomId" } else { "UID" });
                if create {
                    assert_eq!(spec["params"][4]["default"], true);
                } else {
                    for field in &spec["params"].as_array().unwrap()[2..] {
                        assert!(field["default"].is_null());
                        assert_eq!(field["nullable"], true);
                    }
                }
                continue;
            }
            if route.method() == Method::DELETE {
                assert!(route.is_rust(), "{}", route.path());
                let spec = route.spec().expect("deletes have SDK contracts");
                assert_eq!(spec["responses"][0]["code"], 204);
                assert_eq!(spec["responses"][0]["model"], "none");
                assert!(!route.labels().dry_run && !route.labels().cache && route.labels().abuse.is_empty());
                continue;
            }
            assert!(route.event().is_none() && route.audit().is_none(), "{}", route.path());
            assert!(route.aliases().is_empty(), "{}", route.path());
            assert!(
                !route.labels().dry_run && !route.labels().cache && route.labels().abuse.is_empty(),
                "{}",
                route.path()
            );
            let scopes: &[&str] = match route.name() {
                "listRuntimes" | "listFunctionFrameworks" | "listTemplates" | "getTemplate" => &["public"],
                _ if route.path().contains("/executions") => EXECUTIONS_READ,
                _ => READ,
            };
            assert_eq!(route.scopes(), scopes, "{}", route.path());
        }
    }
}
