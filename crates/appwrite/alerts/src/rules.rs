//! A usage monitor's rules: query strings that must all hold for it to fire. That is one
//! comparison of a metric with a threshold, optionally scoped to a resource with
//! `equal('resourceType', …)` and `equal('resourceId', …)`. Without a scope the monitor watches
//! the whole project.
//!
//! PHP: `Appwrite\Alert\Rules`, with the registry of `app/config/alerts.json` and what the edition
//! adds to it.
use appwrite_core::platform::AlertRegistry;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::Query;
use utopia_query::Value;

const RESOURCE_TYPE: &str = "resourceType";
const RESOURCE_ID: &str = "resourceId";

/// `Comparator::values()`.
const COMPARATORS: [&str; 4] = ["greaterThan", "greaterThanEqual", "lessThan", "lessThanEqual"];

/// `resources` of `app/config/alerts.json`: each resource type and the project collection its
/// resources are stored in, `None` for the project itself.
const RESOURCES: [(&str, Option<&str>); 5] = [
    ("project", None),
    ("database", Some("databases")),
    ("bucket", Some("buckets")),
    ("function", Some("functions")),
    ("site", Some("sites")),
];

/// `metrics` of `app/config/alerts.json`: each metric and the resource types it is recorded for.
const METRICS: [(&str, &[&str]); 37] = [
    ("network.requests", &["project"]),
    ("network.inbound", &["project"]),
    ("network.outbound", &["project"]),
    ("network.bandwidth", &["project"]),
    ("executions", &["project", "function", "site"]),
    ("executions.mbSeconds", &["project", "function", "site"]),
    ("functions.executions", &["project"]),
    ("sites.executions", &["project"]),
    ("compute.mbSeconds", &["project"]),
    ("functions.mbSeconds", &["project"]),
    ("sites.mbSeconds", &["project"]),
    ("realtime.connections", &["project"]),
    ("realtime.messages.sent", &["project"]),
    ("realtime.bandwidth", &["project"]),
    ("webhooks.events.sent", &["project"]),
    ("webhooks.events.failed", &["project"]),
    ("webhooks", &["project"]),
    ("users.mau", &["project"]),
    ("auth.method.phone", &["project"]),
    ("users", &["project"]),
    ("databases.operations.reads", &["project", "database"]),
    ("databases.operations.writes", &["project", "database"]),
    ("collections", &["project", "database"]),
    ("documents", &["project", "database"]),
    ("databases.storage", &["project", "database"]),
    ("storage", &["project", "bucket", "database", "function", "site"]),
    ("files.storage", &["project"]),
    ("messages.sent", &["project"]),
    ("messages.sms.sent", &["project"]),
    ("messages.failed", &["project"]),
    ("topics", &["project"]),
    ("avatars.screenshotsGenerated", &["project"]),
    ("renditions.success", &["project"]),
    ("renditions.failed", &["project"]),
    ("videos.mbSeconds", &["project"]),
    ("videos", &["project"]),
    ("videos.storage", &["project"]),
];

fn resources(added: AlertRegistry) -> impl Iterator<Item = &'static (&'static str, Option<&'static str>)> {
    RESOURCES.iter().chain(added.resources)
}

fn metrics(added: AlertRegistry) -> impl Iterator<Item = &'static (&'static str, &'static [&'static str])> {
    METRICS.iter().chain(added.metrics)
}

/// The project collection the resources of `resource_type` are stored in, `None` for the project
/// itself.
pub fn collection(resource_type: &str, added: AlertRegistry) -> Option<&'static str> {
    resources(added).find(|(name, _)| *name == resource_type).and_then(|(_, collection)| *collection)
}

pub fn invalid(message: impl Into<String>) -> Error {
    Error::with_message(ErrorType::MonitorRulesInvalid, message.into())
}

pub struct Rules {
    /// The rules, normalized to their JSON form.
    pub rules: Vec<String>,
    pub metric: String,
    pub comparator: &'static str,
    pub threshold: f64,
    pub resource_type: String,
    pub resource_id: String,
}

impl Rules {
    /// Parses the rules of a request, each with the key it has in the request's list. The error
    /// names the rule that is not accepted and why.
    pub fn parse(queries: &[(String, String)], added: AlertRegistry) -> Result<Self> {
        let mut comparison: Option<(String, &'static str, Value)> = None;
        let mut resource_type: Option<String> = None;
        let mut resource_id: Option<String> = None;

        for (index, query) in queries {
            let query = Query::parse(query, false)
                .map_err(|error| invalid(format!("Rule {index} is not a valid query: {}", error.message())))?;
            let method = query.method().as_str();
            let attribute = query.attribute();
            let values = query.values();
            // `$values[0]` of a list of one.
            let value = if values.len() == 1 && values.is_list() { values.values().next() } else { None };

            if attribute == RESOURCE_TYPE || attribute == RESOURCE_ID {
                let value = match value {
                    Some(Value::Str(value)) if method == "equal" && !value.is_empty() => {
                        String::from_utf8_lossy(value.as_bytes()).into_owned()
                    }
                    _ => {
                        return Err(invalid(format!(
                            "Rule {index} must be equal('{attribute}', [<value>]) with one value."
                        )));
                    }
                };
                let scope = if attribute == RESOURCE_TYPE { &mut resource_type } else { &mut resource_id };
                if scope.is_some() {
                    return Err(invalid(format!("Only one rule may set '{attribute}'.")));
                }
                *scope = Some(value);
                continue;
            }

            let Some(comparator) = COMPARATORS.into_iter().find(|comparator| *comparator == method) else {
                return Err(invalid(format!(
                    "Rule {index} uses '{method}'. A metric is compared with {}.",
                    COMPARATORS.join(", ")
                )));
            };
            if !metrics(added).any(|(metric, _)| *metric == attribute) {
                let metrics: Vec<&str> = metrics(added).map(|(metric, _)| *metric).collect();
                return Err(invalid(format!(
                    "Rule {index} compares '{attribute}', which is not a metric. Metrics: {}.",
                    metrics.join(", ")
                )));
            }
            let threshold = match value {
                Some(threshold @ (Value::Int(_) | Value::Float(_))) => threshold.clone(),
                _ => return Err(invalid(format!("Rule {index} must compare '{attribute}' with one number."))),
            };
            if comparison.is_some() {
                return Err(invalid("A monitor takes one metric comparison."));
            }
            comparison = Some((attribute.to_owned(), comparator, threshold));
        }

        let Some((metric, comparator, threshold)) = comparison else {
            return Err(invalid(
                "A monitor needs one rule comparing a metric with a threshold, such as greaterThan('network.outbound', [5000]).",
            ));
        };
        let is_scoped = resource_type.is_some();
        let resource_type = resource_type.unwrap_or_else(|| "project".to_owned());

        if !resources(added).any(|(name, _)| *name == resource_type) {
            let resources: Vec<&str> = resources(added).map(|(name, _)| *name).collect();
            return Err(invalid(format!(
                "Resource type '{resource_type}' cannot be monitored. Resource types: {}.",
                resources.join(", ")
            )));
        }
        if resource_id.is_some() && !is_scoped {
            return Err(invalid("A rule on 'resourceId' needs a rule on 'resourceType'."));
        }
        let recorded = metrics(added).find(|(name, _)| *name == metric).map(|(_, resources)| *resources);
        if !recorded.is_some_and(|resources| resources.contains(&resource_type.as_str())) {
            return Err(invalid(format!("Metric '{metric}' is not recorded for resource type '{resource_type}'.")));
        }

        let number = threshold.to_double();
        let query = match comparator {
            "greaterThan" => Query::greater_than(metric.as_str(), threshold),
            "greaterThanEqual" => Query::greater_than_equal(metric.as_str(), threshold),
            "lessThan" => Query::less_than(metric.as_str(), threshold),
            _ => Query::less_than_equal(metric.as_str(), threshold),
        };
        let mut rules = vec![query.to_json()?];
        if is_scoped {
            rules.push(Query::equal(RESOURCE_TYPE, [resource_type.as_str()]).to_json()?);
        }
        if let Some(resource_id) = &resource_id {
            rules.push(Query::equal(RESOURCE_ID, [resource_id.as_str()]).to_json()?);
        }

        Ok(Self {
            rules,
            metric,
            comparator,
            threshold: number,
            resource_type,
            resource_id: resource_id.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    /// The registry is `app/config/alerts.json`, in its order: the errors list it.
    #[test]
    fn the_registry_is_the_configuration() {
        let config: Value = serde_json::from_str(include_str!("../../../../app/config/alerts.json")).unwrap();

        let resources: Vec<(&str, Option<&str>)> = config["resources"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, resource)| (name.as_str(), resource["collection"].as_str()))
            .collect();
        assert_eq!(resources, RESOURCES);
        // No resource type is closed to project monitors.
        assert!(config["resources"].as_object().unwrap().values().all(|resource| resource.get("project").is_none()));

        let metrics: Vec<(&str, Vec<&str>)> = config["metrics"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, metric)| {
                (name.as_str(), metric["resources"].as_object().unwrap().keys().map(String::as_str).collect())
            })
            .collect();
        let registry: Vec<(&str, Vec<&str>)> =
            METRICS.iter().map(|(name, resources)| (*name, resources.to_vec())).collect();
        assert_eq!(metrics, registry);

        // What an edition adds is accepted, and listed after CE's.
        let added = AlertRegistry {
            resources: &[("sandbox", Some("sandboxes"))],
            metrics: &[("sandboxes.running", &["sandbox"])],
            ..AlertRegistry::default()
        };
        let rule = |index: &str, query: &str| (index.to_owned(), query.to_owned());
        let queries = [
            rule("0", r#"{"method":"greaterThan","attribute":"sandboxes.running","values":[1]}"#),
            rule("1", r#"{"method":"equal","attribute":"resourceType","values":["sandbox"]}"#),
        ];
        assert_eq!(Rules::parse(&queries, added).unwrap().resource_type, "sandbox");
        assert!(Rules::parse(&queries, AlertRegistry::default()).is_err());
        assert_eq!(collection("sandbox", added), Some("sandboxes"));
    }
}
