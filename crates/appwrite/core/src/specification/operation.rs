//! SDK method selection and OpenAPI operation metadata from route declarations.

use std::io;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::response::{Response, responses};
use super::{Models, Specification, entries};

#[derive(Deserialize)]
struct Parameter {
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    optional: bool,
}

#[derive(Deserialize)]
struct Limit {
    by: Vec<String>,
    limit: i64,
    seconds: i64,
}

impl Limit {
    fn rate_key(&self) -> String {
        self.by
            .iter()
            .map(|part| match part.strip_prefix("param.") {
                Some(name) => format!("{name}:{{param-{name}}}"),
                None => format!("{part}:{{{part}}}"),
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Declaration {
    method: String,
    path: String,
    summary: String,
    namespace: String,
    group: Option<String>,
    scopes: Vec<String>,
    limits: Vec<Limit>,
    params: Vec<Parameter>,
    sdk_methods: Option<Vec<Value>>,
    sdk_aliases: Option<Vec<Value>>,
    #[serde(default)]
    current_first: bool,
}

impl Declaration {
    fn path(&self) -> String {
        self.path
            .strip_prefix("/v1")
            .unwrap_or(&self.path)
            .split('/')
            .map(|segment| {
                let Some(name) = segment.strip_prefix(':') else { return segment.to_owned() };
                let parameter = self.params.iter().find(|p| p.name == name || p.aliases.iter().any(|a| a == name));
                parameter.map_or_else(|| segment.to_owned(), |p| format!("{{{}}}", p.name))
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    fn rate_key(&self) -> Value {
        let Some(first) = self.limits.first() else { return json!("url:{url},ip:{ip}") };
        let mut keys: Vec<_> = self
            .limits
            .iter()
            .filter(|item| item.limit == first.limit && item.seconds == first.seconds)
            .map(Limit::rate_key)
            .collect();
        if keys.len() == 1 { json!(keys.remove(0)) } else { json!(keys) }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Method {
    sdk: String,
    #[serde(default)]
    sdk_summary: String,
    description: String,
    auth: Vec<String>,
    responses: Vec<Response>,
    content_type: Option<String>,
    #[serde(default)]
    parameters: Vec<Parameter>,
    deprecated: Option<Value>,
    public: Option<bool>,
    #[serde(default)]
    packaging: bool,
    #[serde(default)]
    preview_only: bool,
    #[serde(default)]
    preview_only_platforms: Vec<String>,
    #[serde(default)]
    location_auth: Vec<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

impl Method {
    fn platforms(&self, preview: bool) -> Vec<&'static str> {
        let mut result = Vec::new();
        if !preview && self.preview_only {
            return result;
        }
        for auth in &self.auth {
            let platform = match auth.as_str() {
                "Admin" => "console",
                "Session" => "client",
                "JWT" | "Key" => "server",
                _ => continue,
            };
            if !result.contains(&platform) && (preview || !self.preview_only_platforms.iter().any(|p| p == platform)) {
                result.push(platform);
            }
        }
        result
    }

    fn binding(&self) -> &str {
        self.location_auth.first().map_or("Project", String::as_str)
    }

    fn description(&self, root: &Path) -> io::Result<String> {
        if self.description.ends_with(".md") {
            std::fs::read_to_string(root.join(self.description.trim_start_matches('/')))
        } else {
            Ok(self.description.clone())
        }
    }

    // Match Template::fromCamelCaseToDash, including acronym and number boundaries.
    fn demo(&self, namespace: &str) -> String {
        let mut result = format!("{}/", namespace.to_ascii_lowercase());
        let bytes = self.sdk.as_bytes();
        for (i, &byte) in bytes.iter().enumerate() {
            if i > 0 {
                let previous = bytes[i - 1];
                if (byte.is_ascii_uppercase() && bytes.get(i + 1).is_some_and(u8::is_ascii_lowercase))
                    || (previous.is_ascii_lowercase() && !byte.is_ascii_lowercase() && !byte.is_ascii_whitespace())
                    || (previous.is_ascii_uppercase() && (byte.is_ascii_digit() || byte == b'_'))
                {
                    result.push('-');
                }
            }
            if byte != b' ' && byte != b'_' {
                result.push(byte.to_ascii_lowercase() as char);
            }
        }
        result.push_str(".md");
        result
    }
}

/// A selected OpenAPI operation.
pub struct Operation {
    pub namespace: String,
    pub path: String,
    pub method: String,
    pub metadata: Value,
}

pub struct Selection<'a> {
    spec: &'a Specification<'a>,
    target: Option<&'a str>,
    preview: bool,
    schemes: Value,
    root: &'a Path,
}

impl Specification<'_> {
    pub fn select<'a>(&'a self, root: &'a Path, target: Option<&'a str>, preview: bool) -> Selection<'a> {
        Selection { spec: self, target, preview, schemes: self.security_schemes(target), root }
    }
}

// Storage is the only module that still supplies rendered operations. Restrict its
// input to that namespace and the selected SDK variant.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StorageInput {
    platform: Option<String>,
    preview: bool,
    file: StorageModel,
    bucket: StorageModel,
    paths: Map<String, Value>,
}

#[derive(Deserialize)]
struct StorageModel {
    name: String,
    rules: Map<String, Value>,
}

impl StorageModel {
    fn into_model(self) -> io::Result<super::Model> {
        if self.name.is_empty() || self.rules.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Empty Storage model"));
        }
        Ok(super::Model { name: self.name, rules: self.rules, ..Default::default() })
    }
}

impl Selection<'_> {
    /// Walk the HTTP registry once, inserting PHP Storage operations at their
    /// module position. Only referenced schemas are emitted for this platform.
    pub fn ce_operations<'a>(
        &self,
        modules: impl IntoIterator<Item = (&'a str, &'a [Value])>,
        storage_input: &[u8],
    ) -> io::Result<super::Operations> {
        let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
        let input: StorageInput = serde_json::from_slice(storage_input)?;
        if input.platform.as_deref() != self.target || input.preview != self.preview || input.paths.is_empty() {
            return Err(invalid("Missing or mismatched Storage operations"));
        }
        let config = self.root.join("app/config");
        let catalogs = super::validator_catalogs(&config)?;
        let models = super::ce_models(
            &config,
            &catalogs,
            super::StorageModels { file: input.file.into_model()?, bucket: input.bucket.into_model()? },
        )?;
        let mut paths = Some(input.paths);
        let mut output = super::Operations::default();
        for (name, definitions) in modules {
            if name != "storage" {
                self.append_module(&mut output, definitions, &models, &catalogs)?;
                continue;
            }
            if !definitions.is_empty() {
                return Err(invalid("Conflicting Rust and PHP Storage declarations"));
            }
            for (path, item) in paths.take().ok_or_else(|| invalid("Duplicate Storage module"))? {
                let Value::Object(methods) = item else {
                    return Err(invalid("Invalid Storage path item"));
                };
                if !path.starts_with("/storage/") || methods.is_empty() {
                    return Err(invalid("Invalid Storage path"));
                }
                for (method, metadata) in methods {
                    if metadata["tags"] != json!(["storage"])
                        || !matches!(method.as_str(), "get" | "post" | "put" | "patch" | "delete")
                    {
                        return Err(invalid("Invalid Storage operation"));
                    }
                    output.insert(Operation { namespace: name.into(), path: path.clone(), method, metadata })?;
                }
            }
        }
        if paths.is_some() {
            return Err(invalid("Storage module missing from registry"));
        }
        output.build_schemas(&models)?;
        Ok(output)
    }

    fn visible(&self, platforms: &[&str]) -> bool {
        self.target.map_or(!platforms.is_empty(), |name| platforms.contains(&name))
    }

    fn credentials(&self, method: &Method, binding: Option<&str>) -> Map<String, Value> {
        let mut keys = Map::new();
        if let Some(key) = binding {
            keys.insert(key.to_owned(), json!([]));
        }
        for key in &method.auth {
            if self.schemes.get(key).is_some() {
                keys.insert(key.clone(), json!([]));
            }
        }
        keys
    }

    fn example_auth(&self, platforms: &[&str], offered: &Map<String, Value>, location: &[&str]) -> Value {
        let mut auth = Map::new();
        for &name in platforms {
            if self.target.is_some_and(|target| target != name) {
                continue;
            }
            let Some(platform) = self.spec.platforms.iter().find(|p| p.name == name) else { continue };
            let count = if name == "server" { 2 } else { 1 };
            let mut keys: Map<String, Value> = offered
                .iter()
                .filter(|(k, _)| platform.keys.contains_key(*k))
                .take(count)
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            for &key in location {
                if platform.keys.contains_key(key) {
                    keys.insert(key.to_owned(), json!([]));
                }
            }
            if self.target.is_some() {
                return entries(keys);
            }
            auth.insert(name.to_owned(), entries(keys));
        }
        entries(auth)
    }

    fn security(&self, method: &Method, platforms: &[&str], operation: &mut Value) {
        let binding = method.binding();
        let path = self.spec.platforms.iter().filter_map(|p| p.keys.get(binding)).find(|key| key["location"] == "path");
        let mut credentials = self.credentials(method, path.is_none().then_some(binding));
        let example = if let Some(key) = path {
            if let Some(param) = key["param"].as_str() {
                operation["x-appwrite"]["config"] = json!({(param):key["config"]});
            }
            self.credentials(method, Some("Project"))
        } else {
            credentials.clone()
        };
        let location: Vec<_> = method
            .location_auth
            .iter()
            .map(String::as_str)
            .filter(|key| method.kind.as_deref() == Some("location") && self.schemes.get(*key).is_some())
            .collect();
        operation["x-appwrite"]["auth"] = self.example_auth(platforms, &example, &location);
        let mut security = vec![entries(credentials.clone())];
        let count = credentials.len();
        for key in location {
            credentials.insert(key.to_owned(), json!([]));
        }
        if credentials.len() != count {
            security.push(entries(credentials));
        }
        operation["security"] = Value::Array(security);
    }

    fn overload(&self, route: &Declaration, method: &Method) -> io::Result<Option<Value>> {
        let platforms = method.platforms(self.preview);
        if !self.visible(&platforms) {
            return Ok(None);
        }
        let params = if method.parameters.is_empty() { &route.params } else { &method.parameters };
        let offered = self.credentials(method, Some(method.binding()));
        let responses: Vec<_> = method.responses.iter().map(Response::sdk).collect();
        let mut result = json!({
            "name": method.sdk, "namespace": route.namespace, "platforms": platforms,
            "summary": method.sdk_summary, "auth": self.example_auth(&platforms,&offered,&[]),
            "parameters": params.iter().map(|p|&p.name).collect::<Vec<_>>(),
            "required": params.iter().filter(|p| !p.optional).map(|p|&p.name).collect::<Vec<_>>(),
            "responses": responses, "description": if method.description.ends_with(".md") {method.description(self.root)?} else {String::new()},
            "demo":method.demo(&route.namespace), "public":method.public.unwrap_or(true),
        });
        if let Some(deprecated) = &method.deprecated {
            result["deprecated"] = deprecated.clone();
        }
        Ok(Some(result))
    }

    /// Append modules in platform registration order to preserve SDK tag and method order.
    pub fn append_module(
        &self,
        output: &mut super::Operations,
        definitions: &[Value],
        models: &Models,
        catalogs: &Map<String, Value>,
    ) -> io::Result<()> {
        for definition in definitions {
            let Some(mut operation) = self.operation(definition, models)? else {
                continue;
            };
            operation.attach_request(definition, catalogs)?;
            output.insert(operation)?;
        }
        Ok(())
    }

    fn operation(&self, definition: &Value, models: &Models) -> io::Result<Option<Operation>> {
        let route: Declaration = serde_json::from_value(definition.clone())?;
        let overloaded = route.sdk_methods.is_some() || route.sdk_aliases.is_some();
        let mut methods = Vec::new();
        if let Some(list) = route.sdk_methods.as_ref().or(route.sdk_aliases.as_ref()) {
            for overrides in list {
                let mut merged = definition.clone();
                if let (Some(base), Some(fields)) = (merged.as_object_mut(), overrides.as_object()) {
                    base.extend(fields.clone());
                }
                methods.push(serde_json::from_value::<Method>(merged)?);
            }
        }
        if route.sdk_methods.is_none() {
            let position = if route.current_first { 0 } else { methods.len() };
            methods.insert(position, serde_json::from_value(definition.clone())?);
        }
        let mut platforms = Vec::new();
        for platform in methods.iter().flat_map(|m| m.platforms(self.preview)) {
            if !platforms.contains(&platform) {
                platforms.push(platform);
            }
        }
        if route.namespace.is_empty() || !self.visible(&platforms) {
            return Ok(None);
        }
        // Platform visibility is the union. The first descriptor still owns the HTTP operation.
        let method = &methods[0];
        let mut name = method.sdk.clone();
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let first = route.limits.first();
        let mut operation = json!({
            "summary": route.summary,
            "operationId": format!("{}{name}",route.namespace),
            "tags":[route.namespace],
            "description":method.description(self.root)?,
            "responses":responses(&method.responses,method.content_type.as_deref().unwrap_or("application/json"),models)?,
            "deprecated":method.deprecated.is_some(),
            "x-appwrite":{
                "group":route.group,
                "demo":method.demo(&route.namespace),
                "rate-limit":first.map_or(0,|limit|limit.limit),
                "rate-time":first.map_or(3600,|limit|limit.seconds),
                "rate-key":route.rate_key(),
                "scope":if route.scopes.len()==1 {json!(route.scopes[0])} else {json!(route.scopes)},
                "platforms":platforms,
                "packaging":method.packaging,
                "public":method.public.unwrap_or(true),
            }
        });
        if let Some(deprecated) = &method.deprecated {
            operation["x-appwrite"]["deprecated"] = deprecated.clone();
        }
        if overloaded {
            let mut descriptors = Vec::new();
            for item in &methods {
                if let Some(descriptor) = self.overload(&route, item)? {
                    descriptors.push(descriptor);
                }
            }
            operation["x-appwrite"]["methods"] = Value::Array(descriptors);
        }
        if !route.scopes.is_empty() {
            self.security(method, &platforms, &mut operation);
        }
        Ok(Some(Operation {
            path: route.path(),
            namespace: route.namespace,
            method: route.method.to_ascii_lowercase(),
            metadata: operation,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specification::Operations;

    fn spec() -> Specification<'static> {
        Specification::from_config("Test", "1", "", "", b"{}", br#"{"keys":{},"platforms":{"server":[],"client":[]}}"#)
            .unwrap()
    }

    fn definition() -> Value {
        json!({
            "method":"PATCH","path":"/v1/items/:itemId","namespace":"items","sdk":"update",
            "summary":"Update item","description":"Update one item.","scopes":["items.write"],
            "auth":["Key"],"limits":[],"params":[
                {"name":"itemId","validator":"UID","description":"Item ID"},
                {"name":"title","validator":"Text","description":"New title","optional":true,"nullable":true}
            ],"responses":[{"code":204,"model":"none"}]
        })
    }

    #[test]
    fn only_selected_methods_contribute_parameters_and_responses() {
        let spec = spec();
        for target in [Some("client"), Some("server"), None] {
            let mut operations = Operations::default();
            let selection = spec.select(Path::new("."), target, false);
            selection.append_module(&mut operations, &[definition()], &Models::new(), &Map::new()).unwrap();
            let rendered: Value = serde_json::from_str(&spec.render(target, operations).unwrap()).unwrap();
            if target == Some("client") {
                assert_eq!(rendered["paths"], json!([]));
                continue;
            }
            let item = &rendered["paths"]["/items/{itemId}"]["patch"];
            assert_eq!(item["operationId"], "itemsUpdate");
            assert_eq!(item["parameters"][0]["in"], "path");
            assert_eq!(item["parameters"][0]["required"], true);
            let schema = &item["requestBody"]["content"]["application/json"]["schema"];
            assert_eq!(schema["properties"]["title"]["nullable"], true);
            assert!(schema.get("required").is_none());
            assert_eq!(item["responses"]["204"], json!({"description":"No content"}));
        }
    }

    #[test]
    fn duplicate_paths_and_unknown_contracts_stop_generation() {
        let spec = spec();
        let selection = spec.select(Path::new("."), None, false);
        for definitions in [
            vec![definition(), definition()],
            {
                let mut route = definition();
                route["params"][1]["validator"] = "Unregistered".into();
                vec![route]
            },
            {
                let mut route = definition();
                route["responses"] = json!([{"code":200,"model":"missing"}]);
                vec![route]
            },
        ] {
            assert!(
                selection.append_module(&mut Operations::default(), &definitions, &Models::new(), &Map::new()).is_err()
            );
        }
    }
}
