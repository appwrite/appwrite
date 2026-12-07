//! The Functions service (`src/Appwrite/Platform/Modules/Functions`).
//!
//! Its reads of stored documents: the functions and a function, a function's deployments and a
//! deployment, its executions and an execution, its variables and a variable. Every route keeps
//! the PHP contract: path, parameters and validators (in declaration order), groups, scopes,
//! labels, status codes, errors and response models, through the client's response format.
//! Executions are read from the executions store ([`appwrite_core::executions`]), as PHP reads
//! them.
//!
//! The writes, the downloads, the builds and everything that calls an executor stay on PHP. What
//! a ported route serves that this port does not is refused as not implemented, naming one of
//! [`unported::Unported`]'s reasons.

use appwrite_core::platform::{Group, Labels, Module, Route};
use utopia_http::Method;

/// The Functions module.
pub struct Functions;

const GROUPS: &[Group] = &[Group::Api, Group::Functions];
const READ: &[&str] = &["functions.read"];
const EXECUTIONS_READ: &[&str] = &["executions.read", "execution.read"];

/// `resourceType` = `RESOURCE_TYPE_FUNCTIONS`.
const LABELS: Labels = Labels { resource_type: Some("functions"), ..Labels::NONE };

/// A Functions route: `METHOD "path"`, then its labels by name (`usage`: `usage.resource`, empty
/// for none). No Functions read has an alias, an event or an audit.
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        usage: $usage:literal,
        action: $action:path
    ) => {
        $crate::Route {
            method: $crate::Method::$method,
            path: $path,
            aliases: &[],
            name: $name,
            namespace: "functions",
            sdk_method: $sdk,
            scopes: $scopes,
            event: None,
            audit: None,
            groups: $crate::GROUPS,
            labels: $crate::Labels { usage_resource: $usage, ..$crate::LABELS },
            action: appwrite_core::action!($action),
        }
    };
}

mod http;
/// The response models, which Sites shares.
pub mod model;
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

    /// `Modules/Functions/Services/Http.php`: the reads, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Functions.routes();
        let routes: Vec<(&str, &str, &str, &str)> =
            routes.iter().map(|route| (route.method.as_str(), route.path, route.name, route.sdk_method)).collect();
        let expected = [
            ("GET", "/v1/functions/:functionId", "getFunction", "get"),
            ("GET", "/v1/functions", "listFunctions", "list"),
            ("GET", "/v1/functions/:functionId/deployments/:deploymentId", "getDeployment", "getDeployment"),
            ("GET", "/v1/functions/:functionId/deployments", "listDeployments", "listDeployments"),
            ("GET", "/v1/functions/:functionId/executions/:executionId", "getExecution", "getExecution"),
            ("GET", "/v1/functions/:functionId/executions", "listExecutions", "listExecutions"),
            ("GET", "/v1/functions/:functionId/variables/:variableId", "getVariable", "getVariable"),
            ("GET", "/v1/functions/:functionId/variables", "listVariables", "listVariables"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` and `functions` groups, acts on a function and names no
    /// event, audit, alias, cache or abuse limit.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Functions.routes() {
            assert_eq!(route.groups, [Group::Api, Group::Functions], "{}", route.path);
            assert_eq!(route.namespace, "functions", "{}", route.path);
            assert_eq!(route.labels.resource_type, Some("functions"), "{}", route.path);
            assert!(route.event.is_none() && route.audit.is_none(), "{}", route.path);
            assert!(route.aliases.is_empty(), "{}", route.path);
            assert!(!route.labels.dry_run && !route.labels.cache && route.labels.abuse.is_empty(), "{}", route.path);
            let scopes: &[&str] = if route.path.contains("/executions") { EXECUTIONS_READ } else { READ };
            assert_eq!(route.scopes, scopes, "{}", route.path);
        }
    }
}
