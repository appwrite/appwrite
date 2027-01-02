use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Number, Value};

use super::{Extensions, Named, Shared};
use crate::{Result, error::invalid};

/// A node of a schema tree: what every schema shares, and its [`Kind`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    /// The title, which also names an enumeration.
    pub title: Option<String>,
    /// What the value means.
    pub description: String,
    /// Whether null is allowed.
    pub nullable: bool,
    /// The default, or null.
    pub default: Value,
    /// The values allowed, or none for any.
    #[serde(rename = "enum")]
    pub values: Vec<Value>,
    /// The format, such as `date-time`.
    pub format: Option<String>,
    /// Whether only responses hold it.
    pub read_only: bool,
    /// Whether only requests hold it.
    pub write_only: bool,
    /// Whether callers should stop using it.
    pub deprecated: bool,
    /// An example, or null.
    pub example: Value,
    /// The `x-` keys.
    pub extensions: Extensions,
    /// The type of the value and what is specific to it.
    #[serde(flatten)]
    pub kind: Kind,
}

/// The type of a schema.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Kind {
    /// Any value.
    #[default]
    Any,
    /// No value: a boolean `false` schema.
    Never,
    /// A boolean.
    Boolean,
    /// An integer.
    Integer(NumericSchema),
    /// A number.
    Number(NumericSchema),
    /// A string.
    String(StringSchema),
    /// A list.
    Array(ArraySchema),
    /// An object.
    Object(ObjectSchema),
    /// Several schemas combined.
    Composite(CompositeSchema),
    /// A `$ref`, left as it is because schemas may be recursive. Follow it
    /// with [`Specification::resolve_schema`](crate::Specification::resolve_schema).
    Reference {
        /// The `$ref`.
        reference: String,
    },
}

/// What is specific to integers and numbers.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumericSchema {
    /// The lowest value.
    pub minimum: Option<Number>,
    /// The highest value.
    pub maximum: Option<Number>,
    /// Whether the value must be above the minimum.
    pub exclusive_minimum: bool,
    /// Whether the value must be below the maximum.
    pub exclusive_maximum: bool,
    /// What the value must be a multiple of.
    pub multiple_of: Option<Number>,
}

/// What is specific to strings.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StringSchema {
    /// The fewest characters.
    pub min_length: Option<i64>,
    /// The most characters.
    pub max_length: Option<i64>,
    /// The pattern the string must match.
    pub pattern: Option<String>,
    /// The name of an annotated enumeration.
    pub enum_name: Option<String>,
    /// The name of each value of an annotated enumeration.
    pub enum_keys: Vec<String>,
    /// Whether values outside the enumeration are allowed.
    pub open: bool,
}

/// What is specific to lists.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArraySchema {
    /// The items.
    pub items: Shared<Schema>,
    /// The fewest items.
    pub min_items: Option<i64>,
    /// The most items.
    pub max_items: Option<i64>,
    /// Whether items must differ.
    pub unique_items: bool,
}

/// What is specific to objects.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectSchema {
    /// The properties by name.
    pub properties: Named<Shared<Schema>>,
    /// The properties an object must have.
    pub required: Vec<String>,
    /// What other properties may hold, when the document says.
    pub additional_properties: Option<AdditionalProperties>,
    /// The fewest properties.
    pub min_properties: Option<i64>,
    /// The most properties.
    pub max_properties: Option<i64>,
}

/// What the properties an object does not list may hold.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum AdditionalProperties {
    /// Whether there may be any.
    Allowed(bool),
    /// The values they take.
    Schema(Shared<Schema>),
}

/// How schemas are combined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Composition {
    /// Exactly one matches.
    OneOf,
    /// At least one matches.
    AnyOf,
    /// All match.
    AllOf,
}

impl Composition {
    /// The keyword, such as `oneOf`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OneOf => "oneOf",
            Self::AnyOf => "anyOf",
            Self::AllOf => "allOf",
        }
    }
}

/// The property that tells which schema of a union a value has.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Discriminator {
    /// The name of the property.
    pub property_name: String,
    /// The schema each value stands for.
    pub mapping: Named<String>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// What is specific to combined schemas.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompositeSchema {
    /// How they are combined, or none when there is only a `not`.
    pub composition: Option<Composition>,
    /// The schemas.
    pub schemas: Vec<Shared<Schema>>,
    /// A schema the value must not match.
    pub not: Option<Shared<Schema>>,
    /// The property that tells them apart.
    pub discriminator: Option<Discriminator>,
    #[serde(rename = "stringEnum")]
    string_enum: Option<Shared<Schema>>,
}

/// A member of a union that is a reference plus the property values that
/// select it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConditionalReference {
    /// The `$ref`.
    pub reference: String,
    /// The values that select it.
    pub conditions: Vec<Condition>,
}

/// A property and the one value it must have.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    /// The name of the property.
    pub property_name: String,
    /// Its value: a boolean, number or string.
    pub value: Value,
}

impl Schema {
    /// Combines schemas, as `new CompositeSchema($composition, $schemas)`
    /// does. Fails on string constants that do not form an enumeration.
    pub fn composite(composition: Composition, schemas: Vec<Shared<Schema>>) -> Result<Self> {
        CompositeSchema::build(Some(composition), schemas, None, None, Self::default(), "#")
    }

    /// The documented string enumeration of a union: closed, open, or
    /// annotated with a title per value.
    ///
    /// A `oneOf` or `anyOf` of string constants gives a closed one. An `anyOf`
    /// that also allows any string gives one with [`StringSchema::open`] set.
    pub fn string_enum(&self) -> Option<&Shared<Schema>> {
        match &self.kind {
            Kind::Composite(composite) => composite.string_enum.as_ref(),
            _ => None,
        }
    }

    /// [`Schema::string_enum`] when it allows values outside the enumeration.
    pub fn open_string_enum(&self) -> Option<&Shared<Schema>> {
        self.string_enum().filter(|schema| schema.string().is_some_and(|string| string.open))
    }

    /// The property values that select each member of a union.
    ///
    /// Reads `oneOf` and `anyOf` members that combine, with `allOf`, one
    /// reference and objects whose required properties have one value each.
    /// Returns none when any member is something else, when conditions
    /// contradict each other, or when a reference repeats. These are hints to
    /// select a model, not validation: members of an `anyOf` may overlap.
    pub fn conditional_references(&self) -> Vec<ConditionalReference> {
        self.read_conditional_references().unwrap_or_default()
    }

    fn read_conditional_references(&self) -> Option<Vec<ConditionalReference>> {
        let Kind::Composite(composite) = &self.kind else { return None };
        if !composite.is_union() || composite.not.is_some() || self.nullable || !self.values.is_empty() {
            return None;
        }

        let mut cases: Vec<ConditionalReference> = Vec::new();
        for branch in &composite.schemas {
            let mut reference: Option<&String> = None;
            let mut conditions: IndexMap<&String, &Value> = IndexMap::new();
            let mut pending = vec![branch];
            while let Some(schema) = pending.pop() {
                if let Kind::Reference { reference: target } = &schema.kind {
                    if reference.replace(target).is_some() {
                        return None;
                    }
                    continue;
                }
                if schema.nullable || !schema.values.is_empty() {
                    return None;
                }
                match &schema.kind {
                    Kind::Composite(nested) => {
                        if nested.composition != Some(Composition::AllOf)
                            || nested.not.is_some()
                            || nested.schemas.is_empty()
                        {
                            return None;
                        }
                        pending.extend(nested.schemas.iter().rev());
                    }
                    Kind::Object(object) => object.read_conditions(&mut conditions)?,
                    _ => return None,
                }
            }

            let reference = reference?;
            if conditions.is_empty() || cases.iter().any(|case| case.reference == *reference) {
                return None;
            }
            cases.push(ConditionalReference {
                reference: reference.clone(),
                conditions: conditions
                    .into_iter()
                    .map(|(name, value)| Condition { property_name: name.clone(), value: value.clone() })
                    .collect(),
            });
        }

        Some(cases)
    }

    fn string(&self) -> Option<&StringSchema> {
        match &self.kind {
            Kind::String(string) => Some(string),
            _ => None,
        }
    }

    fn is_unconstrained_string(&self) -> bool {
        self.string().is_some() && self.values.is_empty() && !self.is_constrained_string()
    }

    fn is_constrained_string(&self) -> bool {
        self.string().is_some_and(|string| {
            string.min_length.is_some()
                || string.max_length.is_some()
                || string.pattern.is_some()
                || self.format.is_some()
        })
    }

    fn string_constant(&self) -> Option<&str> {
        match (&self.kind, self.values.as_slice()) {
            (Kind::String(_) | Kind::Any, [Value::String(value)]) => Some(value),
            _ => None,
        }
    }

    fn allows_literal(&self, value: &Value) -> bool {
        match &self.kind {
            Kind::String(_) => value.is_string() && !self.is_constrained_string(),
            Kind::Integer(numeric) | Kind::Number(numeric) => {
                let Value::Number(number) = value else { return false };
                let whole = number.as_f64().is_some_and(|float| float.floor() == float);
                (matches!(self.kind, Kind::Number(_)) || whole)
                    && *numeric == NumericSchema::default()
                    && self.format.is_none()
            }
            Kind::Boolean => value.is_boolean() && self.format.is_none(),
            Kind::Any => self.format.is_none(),
            _ => false,
        }
    }
}

impl ObjectSchema {
    fn read_conditions<'a>(&'a self, conditions: &mut IndexMap<&'a String, &'a Value>) -> Option<()> {
        if self.properties.is_empty()
            || self.additional_properties.is_some()
            || self.min_properties.is_some()
            || self.max_properties.is_some()
            || self.required.iter().any(|name| !self.properties.contains_key(name))
        {
            return None;
        }
        for (name, property) in &self.properties {
            let [value] = property.values.as_slice() else { return None };
            let scalar = matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_));
            if !self.required.contains(name) || property.nullable || !scalar || !property.allows_literal(value) {
                return None;
            }
            if conditions.insert(name, value).is_some_and(|previous| previous != value) {
                return None;
            }
        }
        Some(())
    }
}

impl CompositeSchema {
    /// Combines schemas, whose shared fields are in `schema`.
    pub(crate) fn build(
        composition: Option<Composition>,
        mut schemas: Vec<Shared<Schema>>,
        not: Option<Shared<Schema>>,
        discriminator: Option<Discriminator>,
        schema: Schema,
        location: &str,
    ) -> Result<Schema> {
        let plain = not.is_none() && schema.values.is_empty() && discriminator.is_none();
        let mut composite = Self { composition, schemas: Vec::new(), not, discriminator, string_enum: None };

        if plain && let Some(index) = open_enum_index(composition, &schemas) {
            let mut branch = Schema::clone(&schemas[index]);
            if let Kind::String(string) = &mut branch.kind {
                string.enum_name = string.enum_name.take().or_else(|| schema.title.clone());
                string.open = true;
            }
            schemas[index] = Shared::new(branch);
        }
        composite.schemas = schemas;
        if plain && composite.is_union() {
            composite.string_enum = composite.read_string_enum(&schema, location)?;
        }

        Ok(Schema { kind: Kind::Composite(composite), ..schema })
    }

    fn is_union(&self) -> bool {
        matches!(self.composition, Some(Composition::OneOf | Composition::AnyOf))
    }

    fn read_string_enum(&self, schema: &Schema, location: &str) -> Result<Option<Shared<Schema>>> {
        let mut constants: Vec<(&str, Option<&str>)> = Vec::new();
        let mut nested: Vec<&Shared<Schema>> = Vec::new();
        let mut enumerations: Vec<&Shared<Schema>> = Vec::new();
        let mut open = false;
        let mut unreadable = false;
        let mut other = false;

        for branch in &self.schemas {
            if matches!(branch.kind, Kind::Reference { .. }) {
                unreadable = true;
            } else if branch.is_unconstrained_string() {
                open = true;
            } else if branch.is_constrained_string() && branch.values.is_empty() {
                unreadable = true;
            } else if let Some(inner) = branch
                .string_enum()
                .filter(|inner| !inner.values.is_empty() && inner.string().is_some_and(|string| !string.open))
            {
                nested.push(inner);
            } else if let Some(value) = branch.string_constant() {
                constants.push((value, branch.title.as_deref()));
            } else if branch.string().is_some() && branch.values.len() > 1 {
                enumerations.push(branch);
            } else {
                other = true;
            }
        }

        if unreadable {
            return Ok(None);
        }
        let annotated = !constants.is_empty() || !nested.is_empty();
        if annotated && (other || !enumerations.is_empty() || (!constants.is_empty() && !nested.is_empty())) {
            return invalid(format!("Invalid annotated string enumeration at {location}"));
        }
        if open && self.composition != Some(Composition::AnyOf) {
            return Ok(None);
        }
        if !constants.is_empty() {
            return Ok(Some(Shared::new(from_constants(&constants, open, schema))));
        }
        if !open || other {
            return Ok(None);
        }

        Ok(match (nested.as_slice(), enumerations.as_slice()) {
            ([], [enumeration]) => Some(Shared::clone(enumeration)),
            ([inner], []) => Some(Shared::new(opened(inner, schema))),
            _ => None,
        })
    }
}

/// The one branch of an `anyOf` that lists strings, when the others allow any.
fn open_enum_index(composition: Option<Composition>, schemas: &[Shared<Schema>]) -> Option<usize> {
    if composition != Some(Composition::AnyOf) {
        return None;
    }
    let mut found = None;
    let mut open = false;
    for (index, schema) in schemas.iter().enumerate() {
        schema.string()?;
        if schema.values.is_empty() {
            if !schema.is_unconstrained_string() {
                return None;
            }
            open = true;
        } else if schema.values.len() < 2 || found.replace(index).is_some() {
            return None;
        }
    }
    found.filter(|_| open)
}

fn from_constants(constants: &[(&str, Option<&str>)], open: bool, schema: &Schema) -> Schema {
    let keys: Option<Vec<String>> =
        constants.iter().map(|(_, title)| title.filter(|title| !title.is_empty()).map(str::to_owned)).collect();
    Schema {
        title: schema.title.clone(),
        description: schema.description.clone(),
        nullable: schema.nullable,
        default: schema.default.clone(),
        values: constants.iter().map(|(value, _)| Value::from(*value)).collect(),
        extensions: schema.extensions.clone(),
        kind: Kind::String(StringSchema {
            enum_name: schema.title.clone(),
            enum_keys: keys.unwrap_or_default(),
            open,
            ..StringSchema::default()
        }),
        ..Schema::default()
    }
}

/// A closed enumeration inside a union that also allows any string. What the
/// union says about itself wins.
fn opened(inner: &Schema, schema: &Schema) -> Schema {
    let string = inner.string().cloned().unwrap_or_default();
    Schema {
        title: schema.title.clone().or_else(|| inner.title.clone()),
        description: if schema.description.is_empty() { &inner.description } else { &schema.description }.clone(),
        nullable: schema.nullable || inner.nullable,
        default: if schema.default.is_null() { &inner.default } else { &schema.default }.clone(),
        values: inner.values.clone(),
        extensions: if schema.extensions.is_empty() { &inner.extensions } else { &schema.extensions }.clone(),
        kind: Kind::String(StringSchema {
            enum_name: schema.title.clone().or(string.enum_name),
            enum_keys: string.enum_keys,
            open: true,
            ..StringSchema::default()
        }),
        ..Schema::default()
    }
}
