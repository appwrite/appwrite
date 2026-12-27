//! The Sites service (`src/Appwrite/Platform/Modules/Sites`).
//!
//! Its reads of stored documents: the sites and a site, a site's deployments and a deployment,
//! its logs and a log, its variables and a variable. Every route keeps the PHP contract: path,
//! parameters and validators (in declaration order), groups, scopes, labels, status codes, errors
//! and response models, through the client's response format. Logs are executions, read from the
//! executions store ([`appwrite_core::executions`]) as PHP reads them. The models are the ones
//! Functions renders ([`appwrite_compute::model`]).
//!
//! The writes, the downloads, the builds, the frameworks, templates and specifications stay on
//! PHP.
#![forbid(unsafe_code)]

use appwrite_core::platform::{Group, Labels, Module, Route};
#[cfg(test)]
use utopia_http::Method;

/// The Sites module.
pub struct Sites;

const GROUPS: &[Group] = &[Group::Api, Group::Sites];
const READ: &[&str] = &["sites.read"];
const LOG_READ: &[&str] = &["log.read"];

/// `resourceType` = `RESOURCE_TYPE_SITES`.
const LABELS: Labels = Labels { resource_type: Some("sites"), ..Labels::NONE };

mod http;

impl Module for Sites {
    fn name(&self) -> &'static str {
        "sites"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Modules/Sites/Services/Http.php`: the declared actions, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Sites.routes();
        let routes: Vec<(&str, &str, &str, &str)> = routes
            .iter()
            .map(|route| (route.method().as_str(), route.path(), route.name(), route.sdk_method()))
            .collect();
        let expected = [
            ("POST", "/v1/sites", "createSite", "create"),
            ("GET", "/v1/sites/:siteId", "getSite", "get"),
            ("GET", "/v1/sites", "listSites", "list"),
            ("PUT", "/v1/sites/:siteId", "updateSite", "update"),
            ("DELETE", "/v1/sites/:siteId", "deleteSite", "delete"),
            ("GET", "/v1/sites/frameworks", "listFrameworks", "listFrameworks"),
            ("GET", "/v1/sites/runtimes", "listRuntimes", "listRuntimes"),
            ("POST", "/v1/sites/:siteId/deployments", "createDeployment", "createDeployment"),
            ("POST", "/v1/sites/:siteId/deployments/template", "createTemplateDeployment", "createTemplateDeployment"),
            ("POST", "/v1/sites/:siteId/deployments/vcs", "createVcsDeployment", "createVcsDeployment"),
            ("GET", "/v1/sites/:siteId/deployments/:deploymentId", "getDeployment", "getDeployment"),
            ("GET", "/v1/sites/:siteId/deployments", "listDeployments", "listDeployments"),
            ("PATCH", "/v1/sites/:siteId/deployment", "updateSiteDeployment", "updateSiteDeployment"),
            ("DELETE", "/v1/sites/:siteId/deployments/:deploymentId", "deleteDeployment", "deleteDeployment"),
            (
                "GET",
                "/v1/sites/:siteId/deployments/:deploymentId/download",
                "getDeploymentDownload",
                "getDeploymentDownload",
            ),
            (
                "POST",
                "/v1/sites/:siteId/deployments/duplicate",
                "createDuplicateDeployment",
                "createDuplicateDeployment",
            ),
            (
                "PATCH",
                "/v1/sites/:siteId/deployments/:deploymentId/status",
                "updateDeploymentStatus",
                "updateDeploymentStatus",
            ),
            ("GET", "/v1/sites/:siteId/logs/:logId", "getLog", "getLog"),
            ("GET", "/v1/sites/:siteId/logs", "listLogs", "listLogs"),
            ("DELETE", "/v1/sites/:siteId/logs/:logId", "deleteLog", "deleteLog"),
            ("POST", "/v1/sites/:siteId/variables", "createVariable", "createVariable"),
            ("GET", "/v1/sites/:siteId/variables/:variableId", "getVariable", "getVariable"),
            ("GET", "/v1/sites/:siteId/variables", "listVariables", "listVariables"),
            ("PUT", "/v1/sites/:siteId/variables/:variableId", "updateVariable", "updateVariable"),
            ("DELETE", "/v1/sites/:siteId/variables/:variableId", "deleteVariable", "deleteVariable"),
            ("GET", "/v1/sites/templates", "listTemplates", "listTemplates"),
            ("GET", "/v1/sites/templates/:templateId", "getTemplate", "getTemplate"),
            ("GET", "/v1/sites/specifications", "listSpecifications", "listSpecifications"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` group, acts on a site and each Rust read names no event, audit,
    /// alias, cache or abuse limit.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Sites.routes() {
            let groups: &[Group] = match route.name() {
                "listFrameworks" | "listRuntimes" | "listTemplates" | "getTemplate" => &[Group::Api],
                _ => GROUPS,
            };
            assert_eq!(route.groups(), groups, "{}", route.path());
            assert_eq!(route.namespace(), "sites", "{}", route.path());
            let resource_type = match route.name() {
                "createDuplicateDeployment" | "updateDeploymentStatus" => None,
                _ => Some("sites"),
            };
            assert_eq!(route.labels().resource_type, resource_type, "{}", route.path());
            if matches!(
                route.name(),
                "updateSiteDeployment"
                    | "createDuplicateDeployment"
                    | "createTemplateDeployment"
                    | "createVcsDeployment"
                    | "updateDeploymentStatus"
            ) {
                assert!(!route.is_rust());
                let spec = route.spec().expect("deployment SDK contract");
                let (code, model) = match route.name() {
                    "updateSiteDeployment" => (200, "site"),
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
                assert!(fields[0].get("nullable").is_none());
                assert_eq!(fields.last().unwrap()["optional"], true);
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
            if matches!(route.name(), "createSite" | "updateSite") {
                assert!(!route.is_rust());
                let spec = route.spec().expect("configuration SDK contract");
                let create = route.method() == Method::POST;
                assert_eq!(spec["responses"][0]["code"], if create { 201 } else { 200 });
                assert_eq!(spec["responses"][0]["model"], "site");
                assert_eq!(spec["params"][0]["validator"], if create { "CustomId" } else { "UID" });
                continue;
            }
            if matches!(route.name(), "createVariable" | "updateVariable") {
                assert!(!route.is_rust());
                let spec = route.spec().expect("variable SDK contract");
                let create = route.method() == Method::POST;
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
                assert!(!route.is_rust(), "{}", route.path());
                let spec = route.spec().expect("PHP deletes have SDK contracts");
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
                "listRuntimes" => &["public"],
                _ if route.path().contains("/logs") => LOG_READ,
                _ => READ,
            };
            assert_eq!(route.scopes(), scopes, "{}", route.path());
        }
    }
}
