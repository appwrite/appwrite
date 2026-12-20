//! OpenAPI responses and unions. Keep model declaration order when choosing a discriminator.

use std::collections::{HashMap, HashSet};
use std::io;

use serde::Deserialize;
use serde_json::{Map, Value, json};

pub type Models = HashMap<String, Model>;

pub struct Model {
    pub name: String,
    pub conditions: Vec<Condition>,
}

pub struct Condition {
    pub field: String,
    pub value: Value,
    pub required: bool,
    pub allowed: Option<Vec<Value>>,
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
        let rule = model.conditions.iter().find(|c| c.field == field && c.required)?;
        let values = rule.value.as_array().map(Vec::as_slice).unwrap_or_else(|| std::slice::from_ref(&rule.value));
        let mut matched = false;
        for value in values {
            if !scalar(value) {
                return None;
            }
            if rule.allowed.as_ref().is_some_and(|allowed| !allowed.contains(value)) {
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
        for condition in &model.conditions {
            if !condition.required || !scalar(&condition.value) {
                return None;
            }
            fields.insert(&condition.field);
            properties.insert(condition.field.clone(), json!({"enum":[condition.value]}));
            signature.push((&condition.field, condition.value.to_string()));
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
        for rule in &first.conditions {
            if !members.iter().all(|(_, model)| model.conditions.iter().any(|c| c.field == rule.field)) {
                continue;
            }
            common = true;
            if let Some(mapping) = discriminator(&rule.field, members) {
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
