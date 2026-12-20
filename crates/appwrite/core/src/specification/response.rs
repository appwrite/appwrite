//! OpenAPI responses and unions. Keep model declaration order when choosing a discriminator.

use std::collections::HashSet;
use std::io;

use serde::Deserialize;
use serde_json::{Map, Value, json};

/// Registry order determines component order, even for models referenced by several services.
pub type Models = indexmap::IndexMap<String, Model>;

/// A single model definition supplies both the response union and its component schema.
/// Conditions contain only discriminator values. Field rules determine requiredness and enums.
#[derive(Default)]
pub struct Model {
    pub name: String,
    pub rules: Map<String, Value>,
    pub conditions: Map<String, Value>,
    pub additional_properties: bool,
    pub sample: Map<String, Value>,
}

#[derive(Deserialize)]
pub(super) struct Response {
    code: u16,
    model: ResponseType,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ResponseType {
    Single(String),
    Union(Vec<String>),
}

fn reference(name: &str) -> String {
    format!("#/components/schemas/{name}")
}

fn no_content_description(code: u16) -> bool {
    matches!(code, 204 | 301 | 302 | 308)
}

impl Response {
    pub(super) fn sdk(&self) -> Value {
        let mut entry = json!({"code": self.code});
        match &self.model {
            ResponseType::Union(names) => {
                entry["model"] = json!(names.iter().map(|name| reference(name)).collect::<Vec<_>>());
            }
            ResponseType::Single(name) if self.code != 204 => entry["model"] = reference(name).into(),
            _ => {}
        }
        entry
    }

    fn schema(&self, content_type: &str, models: &Models) -> io::Result<(String, Value)> {
        let lookup = |name: &str| {
            models
                .get(name)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("Unresolved response model {name}")))
        };
        match &self.model {
            ResponseType::Single(name) if name == "none" => {
                if content_type == "text/plain" && !no_content_description(self.code) {
                    return Ok(("Text".into(), json!({"type":"string"})));
                }
                let description = match content_type {
                    "image/*" | "image/jpeg" | "image/gif" | "image/png" | "image/svg+xml" | "image/webp"
                    | "image/svg-x" | "image/x-icon" | "image/bmp" => "Image",
                    _ => "File",
                };
                Ok((description.into(), json!({"type":"string","format":"binary"})))
            }
            ResponseType::Single(name) => Ok((lookup(name)?.name.clone(), json!({"$ref":reference(name)}))),
            ResponseType::Union(names) => {
                let mut members = Vec::new();
                for name in names {
                    members.push((name.as_str(), lookup(name)?));
                }
                let description =
                    members.iter().map(|(_, model)| model.name.as_str()).collect::<Vec<_>>().join(", or ");
                Ok((description, union(&members, false)))
            }
        }
    }
}

pub(super) fn responses(items: &[Response], content_type: &str, models: &Models) -> io::Result<Value> {
    let mut output = Map::new();
    for response in items {
        let (mut description, schema) = response.schema(content_type, models)?;
        if no_content_description(response.code) {
            description = "No content".into();
        }
        let mut entry = json!({"description":description});
        // A declared model keeps its schema even when the SDK content type is empty.
        let empty_body =
            matches!(&response.model, ResponseType::Single(name) if name == "none") && content_type.is_empty();
        if response.code != 204 && !empty_body {
            entry["content"] = json!({(content_type):{"schema":schema}});
        }
        output.insert(response.code.to_string(), entry);
    }
    Ok(super::entries(output))
}

fn scalar(value: &Value) -> bool {
    matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_))
}

fn discriminator(field: &str, members: &[(&str, &Model)]) -> Option<Value> {
    let mut mapping = Map::new();
    for &(name, model) in members {
        let condition = model.conditions.get(field)?;
        let rule = model.rules.get(field)?;
        if rule["required"] != true {
            return None;
        }
        let values = condition.as_array().map(Vec::as_slice).unwrap_or_else(|| std::slice::from_ref(condition));
        let mut matched = false;
        for value in values {
            if !scalar(value) {
                return None;
            }
            if rule["enum"].as_array().is_some_and(|allowed| !allowed.contains(value)) {
                continue;
            }
            let key = value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string());
            let target = reference(name);
            if mapping.get(&key).is_some_and(|prior| prior != &target) {
                return None;
            }
            mapping.insert(key, Value::String(target));
            matched = true;
        }
        if !matched {
            return None;
        }
    }
    Some(json!({"propertyName":field,"mapping":mapping}))
}

// Broad string conditions may also match a more specific format. Those branches are inclusive.
fn compound(members: &[(&str, &Model)]) -> Option<Value> {
    let mut signatures = HashSet::new();
    let mut branches = Vec::new();
    let mut fields = HashSet::new();
    for &(name, model) in members {
        let mut properties = Map::new();
        let mut signature = Vec::new();
        for (field, value) in &model.conditions {
            if model.rules.get(field)?["required"] != true || !scalar(value) {
                return None;
            }
            fields.insert(field);
            properties.insert(field.clone(), json!({"enum":[value]}));
            signature.push((field, value.to_string()));
        }
        signature.sort_unstable();
        if signature.is_empty() || !signatures.insert(signature) {
            return None;
        }
        branches.push(json!({"allOf":[
            {"$ref":reference(name)},
            {"type":"object","required":properties.keys().collect::<Vec<_>>(),"properties":properties},
        ]}));
    }
    (members.len() > 1 && fields.len() > 1).then(|| json!({"anyOf":branches}))
}

pub(super) fn union(members: &[(&str, &Model)], inclusive: bool) -> Value {
    let mut common = false;
    let composition = if inclusive { "anyOf" } else { "oneOf" };
    let mut result =
        json!({(composition):members.iter().map(|(name,_)|json!({"$ref":reference(name)})).collect::<Vec<_>>()});
    if let Some((_, first)) = members.first() {
        for field in first.conditions.keys() {
            if !members.iter().all(|(_, model)| model.conditions.contains_key(field)) {
                continue;
            }
            common = true;
            if let Some(mapping) = discriminator(field, members) {
                result["discriminator"] = mapping;
                return result;
            }
        }
    }
    if common && let Some(schema) = compound(members) {
        return schema;
    }
    result
}

impl Model {
    pub(super) fn named(name: &str) -> Self {
        Self { name: name.into(), ..Self::default() }
    }

    pub(super) fn required(
        &mut self,
        field: &str,
        kind: impl Into<Value>,
        description: &str,
        default: impl Into<Value>,
        example: impl Into<Value>,
    ) {
        self.rules.insert(
            field.into(),
            json!({
                "required":true,"type":kind.into(),"description":description,
                "default":default.into(),"example":example.into()
            }),
        );
    }

    /// Add an optional field to a response model, including edition-specific extensions.
    pub fn optional(
        &mut self,
        field: &str,
        kind: impl Into<Value>,
        description: &str,
        default: impl Into<Value>,
        example: impl Into<Value>,
    ) {
        self.required(field, kind, description, default, example);
        self.rules[field]["required"] = false.into();
    }
}
