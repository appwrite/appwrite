//! Which events a subscription's queries let through (PHP: `RuntimeQuery`).
//!
//! A subscription's queries are read once, when it is made. Each event's payload is then held
//! against them as PHP holds it: values are equal only with the same type, and ordered as
//! PHP's comparison orders them.

use std::collections::HashMap;

use php_std::{ArrayKey, Str};
use serde_json::Value as Json;
use utopia_database::Query;
use utopia_query::{Array, Method, Value};

/// An event's payload: its top-level fields, as PHP decodes them.
pub(crate) struct Payload(HashMap<String, Value>);

impl Payload {
    /// Reads the payload of a published event. One that is neither an object nor a list has no
    /// fields.
    pub(crate) fn read(text: &str) -> Self {
        match serde_json::from_str::<Json>(text) {
            Ok(Json::Object(fields)) => {
                Self(fields.iter().map(|(name, value)| (name.clone(), decoded(value))).collect())
            }
            // PHP's list has its places as keys.
            Ok(Json::Array(items)) => {
                Self(items.iter().enumerate().map(|(place, value)| (place.to_string(), decoded(value))).collect())
            }
            _ => Self(HashMap::new()),
        }
    }
}

/// `json_decode($json, true)`: an object is an array, also an empty one.
fn decoded(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::Bool(*value),
        Json::Number(number) => match number.as_i64() {
            Some(whole) => Value::Int(whole),
            None => Value::Float(number.as_f64().unwrap_or(0.0)),
        },
        Json::String(text) => Value::Str(Str::from(text.as_str())),
        Json::Array(items) => Value::Array(items.iter().map(decoded).collect()),
        Json::Object(fields) => Value::Array(
            fields
                .iter()
                .map(|(name, value)| (ArrayKey::normalize(Str::from(name.as_str())), decoded(value)))
                .collect::<Array>(),
        ),
    }
}

pub(crate) enum Condition {
    Every(Vec<Condition>),
    Either(Vec<Condition>),
    Field { method: Method, attribute: String, values: Vec<Value> },
}

/// A subscription's queries, ready to be held against payloads.
pub(crate) enum Filter {
    /// No queries, or `select("*")` among them: every event passes.
    All,
    Conditions {
        conditions: Vec<Condition>,
        /// Every attribute the conditions name.
        attributes: Vec<String>,
        /// Whether an `or` is among them, which may pass without all attributes.
        alternatives: bool,
    },
}

impl Filter {
    pub(crate) fn new(queries: &[Query]) -> Self {
        if queries.is_empty() || queries.iter().any(|query| selects_all(query)) {
            return Self::All;
        }
        let conditions: Vec<Condition> = queries.iter().map(|query| condition(query)).collect();
        let (mut attributes, mut alternatives) = (Vec::new(), false);
        for condition in &conditions {
            named(condition, &mut attributes, &mut alternatives);
        }
        Self::Conditions { conditions, attributes, alternatives }
    }

    pub(crate) fn listens_to_all(&self) -> bool {
        matches!(self, Self::All)
    }

    /// Whether an event with this payload passes.
    pub(crate) fn passes(&self, payload: &Payload) -> bool {
        match self {
            Self::All => true,
            Self::Conditions { conditions, attributes, alternatives } => {
                (*alternatives || attributes.iter().all(|attribute| payload.0.contains_key(attribute)))
                    && conditions.iter().all(|condition| holds(condition, payload))
            }
        }
    }
}

fn selects_all(query: &utopia_query::Query) -> bool {
    let mut values = query.values().values();
    query.method() == Method::Select
        && matches!((values.next(), values.next()), (Some(Value::Str(only)), None) if only.as_bytes() == b"*")
}

fn condition(query: &utopia_query::Query) -> Condition {
    match query.method() {
        Method::And => Condition::Every(query.nested().map(condition).collect()),
        Method::Or => Condition::Either(query.nested().map(condition).collect()),
        method => Condition::Field {
            method,
            attribute: query.attribute().to_owned(),
            values: query.values().values().cloned().collect(),
        },
    }
}

fn named(condition: &Condition, attributes: &mut Vec<String>, alternatives: &mut bool) {
    match condition {
        Condition::Field { attribute, .. } => {
            if !attributes.contains(attribute) {
                attributes.push(attribute.clone());
            }
        }
        Condition::Every(conditions) => conditions.iter().for_each(|inner| named(inner, attributes, alternatives)),
        Condition::Either(conditions) => {
            *alternatives = true;
            conditions.iter().for_each(|inner| named(inner, attributes, alternatives));
        }
    }
}

fn holds(condition: &Condition, payload: &Payload) -> bool {
    let (method, attribute, targets) = match condition {
        Condition::Every(conditions) => return conditions.iter().all(|inner| holds(inner, payload)),
        Condition::Either(conditions) => return conditions.iter().any(|inner| holds(inner, payload)),
        Condition::Field { method, attribute, values } => (*method, attribute, values),
    };
    let Some(value) = payload.0.get(attribute) else { return false };
    // PHP reads `$a > $b` as `$b < $a`, which matters for values it cannot order.
    let below = |left: &Value, right: &Value| left.compare(right) < 0;
    let within = |left: &Value, right: &Value| left.compare(right) <= 0;
    let pair = || match targets.as_slice() {
        [low, high] if !matches!(value, Value::Null) => Some((low, high)),
        _ => None,
    };
    match method {
        Method::Equal => targets.iter().any(|target| value.strict_eq(target)),
        Method::NotEqual => !targets.iter().any(|target| value.strict_eq(target)),
        Method::LessThan => targets.iter().any(|target| below(value, target)),
        Method::LessThanEqual => targets.iter().any(|target| within(value, target)),
        Method::GreaterThan => targets.iter().any(|target| below(target, value)),
        Method::GreaterThanEqual => targets.iter().any(|target| within(target, value)),
        Method::Between => pair().is_some_and(|(low, high)| within(low, value) && within(value, high)),
        Method::NotBetween => pair().is_some_and(|(low, high)| below(value, low) || below(high, value)),
        Method::IsNull => matches!(value, Value::Null),
        Method::IsNotNull => !matches!(value, Value::Null),
        _ => false,
    }
}
