//! OpenAPI component schemas from ordered response model rules.
use super::{
    Models,
    request::{example, valid_default},
    response::union,
};
use serde_json::{Map, Value, json};
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn array_items(value: &Value) -> Value {
    if let Some(text) = value.as_str()
        && let Ok(decoded @ (Value::Array(_) | Value::Object(_))) = serde_json::from_str(text)
    {
        return array_items(&decoded);
    }
    let item = match value {
        Value::Array(values) => values.iter().find(|v| !v.is_null()),
        Value::Object(values) => values.values().find(|v| !v.is_null()),
        _ => None,
    };
    match item {
        Some(v @ Value::Array(_)) => json!({"type":"array","items":array_items(v)}),
        Some(Value::Object(_)) => json!({"type":"object","additionalProperties":true}),
        Some(Value::Number(_)) => json!({"type":"number","format":"double"}),
        Some(Value::Bool(_)) => json!({"type":"boolean"}),
        Some(Value::String(_)) => json!({"type":"string"}),
        _ => json!({"type":"object"}),
    }
}

fn normalized(value: &Value, kind: &str) -> io::Result<Value> {
    match (kind, value) {
        ("array", Value::String(text)) if text.is_empty() => Ok(json!([])),
        ("array", Value::Object(map)) if map.is_empty() => Ok(json!([])),
        ("array", Value::Array(_) | Value::String(_)) => example(value, kind),
        ("array", _) => Ok(json!([value])),
        ("object", Value::Array(items)) if items.is_empty() => Ok(json!({})),
        ("object", Value::Object(_) | Value::String(_)) => example(value, kind),
        ("object", _) => Err(invalid("Expected an object example")),
        // PHP casts an array to zero or one for a numeric property example.
        // The enclosing model example retains the original array.
        ("integer" | "number", Value::Array(items)) => Ok(json!(u8::from(!items.is_empty()))),
        ("string", Value::Number(n)) => Ok(n.to_string().into()),
        ("string", Value::Bool(b)) => Ok(if *b { "1" } else { "" }.into()),
        _ => example(value, kind),
    }
}

fn matches_type(value: &Value, kind: &str) -> bool {
    match kind {
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        _ => true,
    }
}

fn enum_schema(rule: &Value, values: &[Value]) -> Value {
    let mut schema = json!({});
    if let Some(title) = rule["enumSDKName"].as_str().filter(|s| !s.is_empty()) {
        schema["title"] = title.into();
    }
    schema["type"] = "string".into();
    schema["oneOf"] = values
        .iter()
        .map(|value| {
            let mut branch = json!({"type":"string","enum":[value]});
            if value.as_str().is_some_and(|s| !s.is_empty()) {
                branch["title"] = value.clone();
            }
            branch
        })
        .collect();
    schema
}

fn property(rule: &Value, required: bool, models: &Models) -> io::Result<Value> {
    let array = rule["array"] == true;
    let description = rule["description"].as_str().unwrap_or_default();
    let default = &rule["default"];
    let sample = &rule["example"];
    let read_only = rule["readOnly"] == true;
    let source = &rule["type"];
    if source == "json" && !array {
        let mut schema = json!({"type":"object","additionalProperties":true,"description":description});
        if !sample.is_null() && sample != "" {
            schema["example"] = normalized(sample, "object")?;
        }
        if read_only {
            schema["readOnly"] = true.into();
        }
        if default.is_object() || default.is_array() {
            schema["default"] = if default.as_array().is_some_and(Vec::is_empty) { json!({}) } else { default.clone() };
        } else if default.is_null() && !required {
            schema["nullable"] = true.into();
        }
        return Ok(schema);
    }

    let mut format = rule["format"].as_str();
    let mut items = None;
    let kind = match source.as_str() {
        Some("string" | "datetime" | "payload" | "id" | "enum") => "string",
        Some("json") => "object",
        Some("array") => {
            items = Some(array_items(sample));
            "array"
        }
        Some("integer") => {
            format = format.or(Some("int32"));
            "integer"
        }
        Some(number @ ("float" | "double")) => {
            format = Some(number);
            "number"
        }
        Some("boolean") => "boolean",
        _ => {
            items = Some(if let Some(names) = source.as_array() {
                let mut members = Vec::new();
                for name in names {
                    let key = name.as_str().ok_or_else(|| invalid("Invalid model name"))?;
                    members.push((key, models.get(key).ok_or_else(|| invalid(format!("Unknown model {key}")))?));
                }
                union(&members, array)
            } else {
                let key = source.as_str().ok_or_else(|| invalid("Invalid model name"))?;
                if !models.contains_key(key) {
                    return Err(invalid(format!("Unknown model {key}")));
                }
                json!({"$ref":format!("#/components/schemas/{key}")})
            });
            "object"
        }
    };
    let outer = if array { "array" } else { kind };
    let mut field = json!({"type":outer,"description":description});
    if array {
        field["items"] = json!({"type":kind});
    }
    if let Some(format) = format.filter(|s| !s.is_empty()) {
        let target = if array { &mut field["items"] } else { &mut field };
        target["format"] = format.into();
    }
    if read_only {
        field["readOnly"] = true.into();
    }
    if !sample.is_null() && (matches!(outer, "string" | "array") || sample != "") {
        field["example"] = normalized(sample, outer)?;
    }
    if let Some(schema) = items {
        if outer == "array" {
            field["items"] = schema;
        } else if schema.get("$ref").is_some() || schema.get("oneOf").is_some() {
            field["allOf"] = json!([schema]);
        } else {
            for (key, value) in schema.as_object().ok_or_else(|| invalid("Invalid union"))? {
                field[key] = value.clone();
            }
        }
    } else {
        if source == "enum"
            && let Some(values) = rule["enum"].as_array().filter(|v| !v.is_empty())
        {
            let schema = enum_schema(rule, values);
            if array {
                field["items"] = schema;
            } else {
                let fields = field.as_object_mut().unwrap();
                fields.shift_remove("type");
                fields.extend(schema.as_object().unwrap().clone());
            }
        }
        if !default.is_null()
            && (source != "datetime" || default == "")
            && matches_type(default, outer)
            && valid_default(&field, default)
        {
            field["default"] = default.clone();
        }
    }
    if !required {
        field["nullable"] = true.into();
    }
    Ok(field)
}

/// Render visible fields in declaration order. Model examples preserve the original
/// sample values even where individual properties need typed OpenAPI examples.
fn component_schema(definition: &super::Model, models: &Models) -> io::Result<Value> {
    let rules = &definition.rules;
    let required: Vec<_> = rules
        .iter()
        .filter(|(_, rule)| rule["hidden"] != true && rule["required"] == true)
        .map(|(key, _)| key)
        .collect();
    let mut schema = json!({"description":definition.name,"type":"object"});
    if !rules.is_empty() {
        schema["properties"] = json!({});
    }
    if definition.additional_properties {
        schema["additionalProperties"] = true.into();
    }
    if !required.is_empty() {
        schema["required"] = json!(required);
    }
    let mut samples = Map::new();
    for (name, rule) in rules {
        if rule["hidden"] == true {
            continue;
        }
        samples.insert(name.clone(), rule["example"].clone());
        schema["properties"][name] = property(rule, rule["required"] == true, models)
            .map_err(|e| invalid(format!("{}.{name}: {e}", definition.name)))?;
    }
    if definition.additional_properties {
        samples.extend(definition.sample.clone());
    }
    schema["example"] = Value::Object(samples);
    Ok(schema)
}

// Restrict discovery to response schemas and SDK response descriptors. An example
// payload may itself contain a string that looks like a schema reference.
fn response_refs(value: &Value, pending: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                match key.as_str() {
                    "$ref" | "model" => {
                        let values = child.as_array().map(Vec::as_slice).unwrap_or_else(|| std::slice::from_ref(child));
                        for item in values {
                            if let Some(name) = item.as_str().and_then(|s| s.strip_prefix("#/components/schemas/")) {
                                pending.push(name.to_owned());
                            }
                        }
                    }
                    "example" | "examples" => (),
                    _ => response_refs(child, pending),
                }
            }
        }
        Value::Array(values) => {
            for child in values {
                response_refs(child, pending);
            }
        }
        _ => (),
    }
}

impl super::Operations {
    /// Resolve transitive model references once, then emit schemas in registry order.
    pub fn build_schemas(&mut self, models: &Models) -> io::Result<()> {
        let mut pending = Vec::new();
        for operation in &self.routes {
            response_refs(&operation.metadata["responses"], &mut pending);
            if let Some(methods) = operation.metadata["x-appwrite"]["methods"].as_array() {
                for method in methods {
                    response_refs(&method["responses"], &mut pending);
                }
            }
        }
        let mut used = std::collections::HashSet::new();
        while let Some(key) = pending.pop() {
            if used.contains(&key) {
                continue;
            }
            let model = models.get(&key).ok_or_else(|| invalid(format!("Unknown component {key}")))?;
            used.insert(key);
            let rules = &model.rules;
            for rule in rules.values().filter(|rule| rule["hidden"] != true) {
                let kind = &rule["type"];
                let types = kind.as_array().map(Vec::as_slice).unwrap_or_else(|| std::slice::from_ref(kind));
                for name in types.iter().filter_map(Value::as_str) {
                    if models.contains_key(name) {
                        pending.push(name.to_owned());
                    }
                }
            }
        }
        let mut schemas = Map::new();
        for (key, definition) in models {
            if used.contains(key) {
                schemas.insert(key.clone(), component_schema(definition, models)?);
            }
        }
        self.schemas = schemas;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specification::{Model, Operation, Operations};

    #[test]
    fn overloads_follow_cycles_in_registry_order_and_skip_examples() {
        let mut operations = Operations::default();
        operations
            .insert(Operation {
                namespace: "items".into(),
                method: "get".into(),
                path: "/items".into(),
                metadata: json!({
                    "responses":{"200":{"example":{"$ref":"#/components/schemas/unused"}}},
                    "x-appwrite":{"methods":[{"responses":[{"model":["#/components/schemas/parent"]}]}]}
                }),
            })
            .unwrap();
        let mut models = Models::new();
        let mut child = Model { name: "Child".into(), ..Model::default() };
        child.rules.insert("back".into(), json!({"type":"parent"}));
        models.insert("child".into(), child);
        models.insert("unused".into(), Model::default());
        let mut parent = Model { name: "Parent".into(), ..Model::default() };
        parent.rules.insert("nested".into(), json!({"type":"child"}));
        parent.rules.insert("secret".into(), json!({"type":"unused","hidden":true}));
        models.insert("parent".into(), parent);
        operations.build_schemas(&models).unwrap();
        assert_eq!(operations.schemas.keys().map(String::as_str).collect::<Vec<_>>(), ["child", "parent"]);
        let previous = operations.schemas.clone();
        models["parent"].rules["nested"]["type"] = json!("missing");
        let error = operations.build_schemas(&models).unwrap_err();
        assert!(error.to_string().contains("Unknown model missing"));
        assert_eq!(operations.schemas, previous);
    }
}
