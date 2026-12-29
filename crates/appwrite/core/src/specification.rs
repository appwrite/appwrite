//! OpenAPI 3 document assembly shared by the SDK variants.
//! Map insertion order, empty PHP arrays and JSON escaping are part of the published format.

mod account;
mod component;
mod compute;
mod database;
mod errors;
mod lists;
mod oauth;
mod operation;
mod policy;
mod project;
mod request;
mod response;
mod reviews;
mod services;
mod storage;
mod usage;

pub use operation::{Operation, Selection};
pub use request::validator_catalogs;
pub use response::{Model, Models};

use std::collections::{HashMap, HashSet};

use php_std::json::{DEFAULT_DEPTH, Error, Flags, encode};
use serde::Deserialize;
use serde_json::{Map, Value, json};

const DATETIME: &str = "2020-10-15T06:38:00.000+00:00";

/// Register response models once in the order used by the CE SDK. In particular,
/// Storage entities precede resource tokens, independently of HTTP module order.
pub fn ce_models(config: &std::path::Path, catalogs: &Map<String, Value>) -> std::io::Result<Models> {
    let mut models = lists::general_and_list_models();
    database::register_database_models(&mut models);
    account::register_account_models(&mut models);
    storage::register_storage_models(&mut models);
    compute::register_compute_models(&mut models);
    project::register_project_models(&mut models, config, catalogs)?;
    oauth::register_oauth_models(&mut models);
    policy::register_policy_models(&mut models);
    usage::register_usage_models(&mut models);
    services::register_services_models(&mut models);
    reviews::register_reviews_models(&mut models);
    errors::register_errors_models(&mut models);
    Ok(models)
}

#[derive(Deserialize)]
pub struct Service {
    pub key: String,
    pub subtitle: String,
    pub docs: bool,
    pub sdk: bool,
    pub platforms: Vec<String>,
}

/// The order of platforms determines the first definition of a shared security scheme.
pub struct Platform {
    pub name: String,
    pub keys: Map<String, Value>,
}

pub struct Specification<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub home: &'a str,
    pub team_email: &'a str,
    pub platforms: Vec<Platform>,
    pub services: Vec<Service>,
}

impl<'a> Specification<'a> {
    /// Read the ordered service catalog and security schemes shared with the Specs task.
    pub fn from_config(
        name: &'a str,
        version: &'a str,
        home: &'a str,
        team_email: &'a str,
        services: &[u8],
        security: &[u8],
    ) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Security {
            keys: Map<String, Value>,
            platforms: Map<String, Value>,
        }

        let services: Map<String, Value> = serde_json::from_slice(services)?;
        let services =
            services.into_iter().map(|(_, service)| serde_json::from_value(service)).collect::<Result<_, _>>()?;
        let security: Security = serde_json::from_slice(security)?;
        let mut platforms = Vec::new();
        for (name, names) in security.platforms {
            let names: Vec<String> = serde_json::from_value(names)?;
            let mut keys = Map::new();
            for key in names {
                let scheme = security.keys.get(&key).filter(|s| s.is_object()).ok_or_else(|| {
                    <serde_json::Error as serde::de::Error>::custom(format!("Invalid SDK security scheme {name}.{key}"))
                })?;
                keys.insert(key, scheme.clone());
            }
            platforms.push(Platform { name, keys });
        }
        Ok(Self { name, version, home, team_email, platforms, services })
    }

    /// Apply edition-specific services and security schemes in declaration order.
    /// A shared key name may describe a different credential on another platform.
    pub fn extend_config(&mut self, services: &[u8], security: &[u8]) -> Result<(), serde_json::Error> {
        let extension = Self::from_config(self.name, self.version, self.home, self.team_email, services, security)?;
        for service in extension.services {
            if let Some(base) = self.services.iter_mut().find(|base| base.key == service.key) {
                *base = service;
            } else {
                self.services.push(service);
            }
        }
        for platform in extension.platforms {
            if let Some(base) = self.platforms.iter_mut().find(|base| base.name == platform.name) {
                base.keys.extend(platform.keys);
            } else {
                self.platforms.push(platform);
            }
        }
        Ok(())
    }
}

/// Keep platform registration order inside each HTTP method group, as in Http::getRoutes.
#[derive(Default)]
pub struct Operations {
    routes: Vec<Operation>,
    registered: HashSet<(String, String)>,
    schemas: Map<String, Value>,
}

impl Operations {
    /// Extract ordered operations for an edition that overrides routes before
    /// resolving the final set of referenced response models.
    pub fn into_routes(self) -> Vec<Operation> {
        self.routes
    }

    pub fn insert(&mut self, operation: Operation) -> std::io::Result<()> {
        if !self.registered.insert((operation.method.clone(), operation.path.clone())) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Duplicate SDK operation {} {}", operation.method, operation.path),
            ));
        }
        self.routes.push(operation);
        Ok(())
    }
}

fn entries(map: Map<String, Value>) -> Value {
    if map.is_empty() { Value::Array(Vec::new()) } else { Value::Object(map) }
}

impl Specification<'_> {
    fn tags(&self, namespaces: &[String], target: Option<&str>) -> Vec<Value> {
        let mut descriptions = HashMap::new();
        for service in &self.services {
            descriptions.insert(service.key.to_ascii_lowercase(), service.subtitle.as_str());
        }
        let mut tags = Vec::new();
        let mut seen = HashSet::new();
        let mut used = HashSet::new();
        for name in namespaces {
            if used.insert(name) {
                let key = name.to_ascii_lowercase();
                let description = descriptions.get(&key).copied().unwrap_or_default();
                tags.push(json!({"name": name, "description": description}));
                seen.insert(key);
            }
        }
        for service in &self.services {
            if !service.docs
                || !service.sdk
                || service.key.is_empty()
                || seen.contains(&service.key.to_ascii_lowercase())
            {
                continue;
            }
            if self.platforms.iter().any(|p| target.is_none_or(|t| t == p.name) && service.platforms.contains(&p.name))
            {
                tags.push(json!({"name": service.key, "description": service.subtitle}));
            }
        }
        tags
    }

    fn security_schemes(&self, target: Option<&str>) -> Value {
        let mut schemes = Map::new();
        for platform in &self.platforms {
            if target.is_some_and(|name| name != platform.name) {
                continue;
            }
            for (name, key) in &platform.keys {
                // Path bindings configure route parameters, not security schemes.
                if key["location"] == "path" {
                    continue;
                }
                let scheme = schemes.entry(name).or_insert_with(|| {
                    let mut definition = key.clone();
                    definition["x-appwrite"]["platforms"] = json!([]);
                    definition
                });
                if let Some(platforms) = scheme["x-appwrite"]["platforms"].as_array_mut() {
                    platforms.push(platform.name.as_str().into());
                }
            }
        }
        for (name, demo) in [
            ("Project", "<YOUR_PROJECT_ID>"),
            ("Key", "<YOUR_API_KEY>"),
            ("Organization", "<YOUR_ORGANIZATION_ID>"),
            ("JWT", "<YOUR_JWT>"),
            ("Locale", "en"),
            ("Mode", ""),
        ] {
            if let Some(scheme) = schemes.get_mut(name) {
                scheme["x-appwrite"]["demo"] = demo.into();
            }
        }
        entries(schemes)
    }

    /// Render a combined document when target is absent, or one platform's document.
    pub fn render(&self, target: Option<&str>, operations: Operations) -> Result<String, Error> {
        let Operations { mut routes, schemas, .. } = operations;
        let methods = ["get", "post", "put", "patch", "delete"];
        routes.sort_by_key(|route| methods.iter().position(|&m| m == route.method).unwrap_or(methods.len()));
        let mut namespaces = Vec::new();
        let mut paths = Map::new();
        for route in routes {
            namespaces.push(route.namespace);
            paths.entry(route.path).or_insert_with(|| json!({}))[route.method] = route.metadata;
        }
        // Sort path keys after collecting tags in HTTP method order.
        paths.sort_keys();
        let mut document = json!({
            "openapi": "3.0.0",
            "info": {
                "version": self.version,
                "title": self.name,
                "description": "Appwrite backend as a service cuts up to 70% of the time and costs required for building a modern application. We abstract and simplify common development tasks behind a REST APIs, to help you develop your app in a fast and secure way. For full API documentation and tutorials go to [https://appwrite.io/docs](https://appwrite.io/docs)",
                "termsOfService": format!("{}/policy/terms", self.home),
                "contact": {
                    "name": format!("{} Team", self.name),
                    "url": format!("{}/support", self.home),
                    "email": self.team_email,
                },
                "license": {
                    "name": "BSD-3-Clause",
                    "url": "https://raw.githubusercontent.com/appwrite/appwrite/master/LICENSE",
                },
            },
            "servers": [
                {"url": "https://cloud.appwrite.io/v1", "description": "Appwrite Cloud endpoint."},
                {
                    "url": "https://{region}.cloud.appwrite.io/v1",
                    "description": "Appwrite Cloud regional endpoint. Replace `{region}` with your project region.",
                    "variables": {"region": {"default": "fra", "description": "Appwrite Cloud region."}},
                },
            ],
            "paths": null,
            "tags": self.tags(&namespaces, target),
            "components": {"schemas": null, "securitySchemes": self.security_schemes(target)},
            "externalDocs": {
                "description": "Full API docs, specs and tutorials",
                "url": format!("{}/docs", self.home),
            },
        });
        // Move the two large maps directly into their ordered slots.
        document["paths"] = entries(paths);
        document["components"]["schemas"] = entries(schemas);
        let value: php_std::Value = php_std::Value::from_json(&document);
        encode(&value, Flags::PRETTY_PRINT, DEFAULT_DEPTH)
    }
}
