use serde_json::{Map, Value};

use super::value::{
    any, extensions, flag, integer, list, number, object, optional_list, optional_object, optional_string, present,
    required_string, strings, text,
};
use crate::{
    Result, Version,
    error::invalid,
    model::{
        AdditionalProperties, ArraySchema, CompositeSchema, Composition, Discriminator, Kind, NumericSchema,
        ObjectSchema, Schema, Shared, StringSchema,
    },
};

/// Reads schemas by the JSON Schema rules of a version: 3.1 adds boolean
/// schemas, lists of types and `const`.
pub(super) struct Reader {
    modern: bool,
}

impl Reader {
    pub(super) fn new(version: Version) -> Self {
        Self { modern: version == Version::V3_1 }
    }

    /// The schema of an object that may have none.
    pub(super) fn field(&self, data: &Map<String, Value>, key: &str, location: &str) -> Result<Option<Shared<Schema>>> {
        data.get(key).map(|raw| self.read(raw, &format!("{location}/{key}"))).transpose()
    }

    pub(super) fn read(&self, raw: &Value, location: &str) -> Result<Shared<Schema>> {
        self.build(raw, location).map(Shared::new)
    }

    fn build(&self, raw: &Value, location: &str) -> Result<Schema> {
        if let Value::Bool(allowed) = raw {
            if !self.modern {
                return invalid(format!("Boolean schemas are only supported by OpenAPI 3.1 at {location}"));
            }
            return Ok(Schema { kind: if *allowed { Kind::Any } else { Kind::Never }, ..Schema::default() });
        }

        let data = object(Some(raw), location)?;
        let mut schema = self.shared(data)?;

        if let Some(constant) = data.get("const").filter(|_| self.modern) {
            if let Some(values) = present(data, "enum") {
                let values = list(values, &format!("{location}/enum"))?;
                if constant.is_array() || constant.is_object() {
                    return self.split_constant(data, constant, schema, location);
                }
                if !values.iter().any(|value| is_same(value, constant)) {
                    return Ok(Schema { kind: Kind::Never, ..schema });
                }
            }
            schema.values = vec![constant.clone()];
        }

        if present(data, "$ref").is_some() {
            return Ok(Schema {
                kind: Kind::Reference { reference: required_string(data, "$ref", location)? },
                ..schema
            });
        }

        let kind = match present(data, "type") {
            None => None,
            Some(Value::String(name)) => Some(name.as_str()),
            Some(Value::Array(names)) if self.modern => {
                let types: Vec<&Value> = names.iter().filter(|name| *name != "null").collect();
                schema.nullable = types.len() != names.len();
                match types.as_slice() {
                    [] => None,
                    [Value::String(name)] => Some(name.as_str()),
                    [_] => return invalid(format!("Invalid schema type at {location}/type")),
                    types => return self.any_type(data, types, schema, location),
                }
            }
            Some(_) => return invalid(format!("Invalid schema type at {location}/type")),
        };

        for composition in [Composition::OneOf, Composition::AnyOf, Composition::AllOf] {
            if let Some(raw) = data.get(composition.as_str()) {
                let location_of = format!("{location}/{}", composition.as_str());
                let schemas = list(raw, &location_of)?
                    .iter()
                    .enumerate()
                    .map(|(index, raw)| self.read(raw, &format!("{location_of}/{index}")))
                    .collect::<Result<_>>()?;
                let not = self.field(data, "not", location)?;
                return CompositeSchema::build(Some(composition), schemas, not, discriminator(data)?, schema, location);
            }
        }
        if let Some(not) = self.field(data, "not", location)? {
            return CompositeSchema::build(None, Vec::new(), Some(not), discriminator(data)?, schema, location);
        }

        let kind = kind.or_else(|| implied_type(data, &schema.values));
        let kind = match kind {
            None => Kind::Any,
            Some("null") => {
                schema.nullable = true;
                Kind::Any
            }
            Some("string" | "file") => {
                if kind == Some("file") {
                    schema.format = Some("binary".to_owned());
                }
                Kind::String(StringSchema {
                    min_length: integer(data, "minLength", location)?,
                    max_length: integer(data, "maxLength", location)?,
                    pattern: optional_string(data, "pattern")?,
                    ..StringSchema::default()
                })
            }
            Some("integer") => Kind::Integer(numeric(data, location)?),
            Some("number") => Kind::Number(numeric(data, location)?),
            Some("boolean") => Kind::Boolean,
            Some("array") => Kind::Array(ArraySchema {
                items: self.field(data, "items", location)?.unwrap_or_default(),
                min_items: integer(data, "minItems", location)?,
                max_items: integer(data, "maxItems", location)?,
                unique_items: flag(data, "uniqueItems"),
            }),
            Some("object") => Kind::Object(self.object(data, location)?),
            Some(name) => return invalid(format!("Unsupported schema type '{name}' at {location}")),
        };
        Ok(Schema { kind, ..schema })
    }

    /// What every kind of schema holds.
    fn shared(&self, data: &Map<String, Value>) -> Result<Schema> {
        Ok(Schema {
            values: optional_list(data, "enum", "schema/enum")?.to_vec(),
            title: optional_string(data, "title")?,
            description: text(data, "description")?,
            nullable: flag(data, "nullable"),
            default: any(data, "default"),
            format: optional_string(data, "format")?,
            read_only: flag(data, "readOnly"),
            write_only: flag(data, "writeOnly"),
            deprecated: flag(data, "deprecated"),
            example: any(data, "example"),
            extensions: extensions(data),
            kind: Kind::Any,
        })
    }

    /// A `const` that is a list or an object, next to an `enum`, has to match
    /// both.
    fn split_constant(
        &self,
        data: &Map<String, Value>,
        constant: &Value,
        schema: Schema,
        location: &str,
    ) -> Result<Schema> {
        let mut rest = data.clone();
        rest.shift_remove("const");
        let constraint = Map::from_iter([("const".to_owned(), constant.clone())]);
        let schemas =
            vec![self.read(&Value::Object(rest), location)?, self.read(&Value::Object(constraint), location)?];
        CompositeSchema::build(Some(Composition::AllOf), schemas, None, discriminator(data)?, schema, location)
    }

    fn any_type(&self, data: &Map<String, Value>, types: &[&Value], schema: Schema, location: &str) -> Result<Schema> {
        let schemas = types
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let location = format!("{location}/type/{index}");
                if !name.is_string() {
                    return invalid(format!("Invalid schema type at {location}"));
                }
                self.read(&Value::Object(Map::from_iter([("type".to_owned(), Value::clone(name))])), &location)
            })
            .collect::<Result<_>>()?;
        CompositeSchema::build(Some(Composition::AnyOf), schemas, None, discriminator(data)?, schema, location)
    }

    fn object(&self, data: &Map<String, Value>, location: &str) -> Result<ObjectSchema> {
        let properties_location = format!("{location}/properties");
        let properties = optional_object(data, "properties", &properties_location)?
            .iter()
            .map(|(name, raw)| Ok((name.clone(), self.read(raw, &format!("{properties_location}/{name}"))?)))
            .collect::<Result<_>>()?;
        Ok(ObjectSchema {
            properties,
            required: strings(optional_list(data, "required", &format!("{location}/required"))?),
            additional_properties: match present(data, "additionalProperties") {
                None => None,
                Some(Value::Bool(allowed)) => Some(AdditionalProperties::Allowed(*allowed)),
                Some(raw) => {
                    Some(AdditionalProperties::Schema(self.read(raw, &format!("{location}/additionalProperties"))?))
                }
            },
            min_properties: integer(data, "minProperties", location)?,
            max_properties: integer(data, "maxProperties", location)?,
        })
    }
}

/// The type of a schema that does not name one: that of its only value, or
/// that of the keywords it uses.
fn implied_type(data: &Map<String, Value>, values: &[Value]) -> Option<&'static str> {
    match values {
        [Value::String(_)] => return Some("string"),
        [Value::Number(_)] => return Some("number"),
        [Value::Bool(_)] => return Some("boolean"),
        _ => {}
    }
    if present(data, "properties").is_some() || data.contains_key("additionalProperties") {
        Some("object")
    } else if present(data, "items").is_some() {
        Some("array")
    } else {
        None
    }
}

fn numeric(data: &Map<String, Value>, location: &str) -> Result<NumericSchema> {
    let mut minimum = number(data, "minimum", location)?;
    let mut maximum = number(data, "maximum", location)?;
    // A 3.1 document gives the bound itself, which may be zero.
    let exclusive = |key: &str, bound: &mut Option<serde_json::Number>| match data.get(key) {
        Some(Value::Number(number)) => {
            *bound = Some(number.clone());
            true
        }
        _ => flag(data, key),
    };
    let exclusive_minimum = exclusive("exclusiveMinimum", &mut minimum);
    let exclusive_maximum = exclusive("exclusiveMaximum", &mut maximum);
    Ok(NumericSchema {
        minimum,
        maximum,
        exclusive_minimum,
        exclusive_maximum,
        multiple_of: number(data, "multipleOf", location)?,
    })
}

fn discriminator(data: &Map<String, Value>) -> Result<Option<Discriminator>> {
    let location = "schema/discriminator";
    let raw = match present(data, "discriminator") {
        None => return Ok(None),
        Some(Value::String(name)) => {
            return Ok(Some(Discriminator {
                property_name: name.clone(),
                mapping: Default::default(),
                extensions: Default::default(),
            }));
        }
        Some(raw) => object(Some(raw), location)?,
    };
    let mapping = optional_object(raw, "mapping", "schema/discriminator/mapping")?
        .iter()
        .map(|(name, reference)| match reference {
            Value::String(reference) => Ok((name.clone(), reference.clone())),
            _ => invalid("Discriminator mappings must be strings"),
        })
        .collect::<Result<_>>()?;
    Ok(Some(Discriminator {
        property_name: required_string(raw, "propertyName", location)?,
        mapping,
        extensions: extensions(raw),
    }))
}

/// Whether two values are equal, where `1` equals `1.0`.
fn is_same(value: &Value, constant: &Value) -> bool {
    match (value, constant) {
        (Value::Number(value), Value::Number(constant)) => value == constant || value.as_f64() == constant.as_f64(),
        _ => value == constant,
    }
}
