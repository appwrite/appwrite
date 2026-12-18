//! Rule-table models rendered as `Response::output()` renders a model, for the services that
//! answer with `php_std` arrays (Functions, Sites): the model's `filter()`, then each
//! rule in order, the document's value as it holds it or the rule's default, `null` for an
//! optional rule it does not hold, a nested model's document through that model, sensitive rules
//! blanked for callers who may not see them, dates given their offset, and an edition's extra
//! attributes last. Each service keeps its own `static` tables and response format filters.
//!
//! `K` is the service's own tag for a model (the kind its format filters match on), `()` when it
//! has none.

use php_std::json::{DEFAULT_DEPTH, ErrorCode};
use php_std::types::{ArrayKey, KeyRef};
use serde::ser::{Error as _, Serialize, SerializeMap, Serializer};
use utopia_database::value::{Array, Ext, to_plain};
use utopia_database::{Document, Value};
use utopia_http::{Response, StatusCode};

use super::ModelAttribute;
use crate::{Error, Result};

/// A rendered value.
pub type Plain = php_std::Value;
/// A rendered model.
pub type Content = php_std::Array;

/// A rule's `default`.
#[derive(Debug, Clone, Copy)]
pub enum Default {
    Str(&'static str),
    Bool(bool),
    Int(i64),
    /// `null`.
    Null,
    /// `[]`.
    List,
    /// A list of strings (`['users']`).
    Strings(&'static [&'static str]),
    /// `new \stdClass()`.
    Object,
    /// `DateTime::now()`.
    Now,
}

impl Default {
    pub fn value(self) -> Value {
        match self {
            Default::Str(s) => Value::from(s),
            Default::Bool(b) => Value::Bool(b),
            Default::Int(i) => Value::Int(i),
            Default::Null => Value::Null,
            Default::List => Value::Array(Array::new()),
            Default::Strings(items) => utopia_database::value::list(items.iter().map(|item| Value::from(*item))),
            Default::Object => Value::Object(Array::new()),
            Default::Now => Value::from(utopia_database::datetime::now().as_str()),
        }
    }
}

/// A rule of a model (`addRule($key, [...])`).
#[derive(Debug, Clone, Copy)]
pub struct Rule<K: 'static = ()> {
    pub key: &'static str,
    /// The rule's `type` as its error names it.
    pub kind: &'static str,
    pub default: Default,
    pub array: bool,
    pub required: bool,
    pub sensitive: bool,
    /// A nested model's rules, for `type` = another model.
    pub model: Option<&'static Model<K>>,
}

/// A required, single, non-sensitive rule.
pub const fn rule<K>(key: &'static str, kind: &'static str, default: Default) -> Rule<K> {
    Rule { key, kind, default, array: false, required: true, sensitive: false, model: None }
}

/// `'array' => true`.
pub const fn array<K>(rule: Rule<K>) -> Rule<K> {
    Rule { array: true, ..rule }
}

/// `'required' => false`.
pub const fn optional<K>(rule: Rule<K>) -> Rule<K> {
    Rule { required: false, ..rule }
}

/// `'sensitive' => true`.
pub const fn sensitive<K>(rule: Rule<K>) -> Rule<K> {
    Rule { sensitive: true, ..rule }
}

/// A model: its rules in order and its `filter()`.
#[derive(Debug)]
pub struct Model<K: 'static = ()> {
    pub kind: K,
    /// The key of the model's list (`BaseList`) that holds its items.
    pub list_key: &'static str,
    pub rules: &'static [Rule<K>],
    pub filter: fn(&mut Document),
}

/// A model without a `filter()`.
pub fn unfiltered(_: &mut Document) {}

/// A content key as PHP normalizes it.
pub fn key(key: &str) -> ArrayKey {
    ArrayKey::normalize(php_std::Str::from(key))
}

/// `Model::formatDatetime()`: a date in the database format with its offset; anything else as
/// it is.
pub fn format_datetime(value: Plain) -> Plain {
    let Plain::Str(text) = &value else { return value };
    if text.as_bytes().get(10) != Some(&b' ') {
        return value;
    }
    let text = String::from_utf8_lossy(text.as_bytes()).into_owned();
    match utopia_database::datetime::format_tz(Some(&text)) {
        Some(formatted) => Plain::from(formatted.as_str()),
        None => value,
    }
}

/// `Response::output($document, $model)`. `sensitive`: whether the caller sees sensitive rules
/// (a key or a privileged user). `attributes`: the rules an edition's model adds after CE's.
pub fn output<K>(
    model: &Model<K>,
    document: &Document,
    sensitive: bool,
    attributes: &[ModelAttribute],
) -> Result<Content> {
    let mut data = document.clone();
    // A value that did not decrypt is never output; the model's default stands in.
    let withheld: Vec<String> = data
        .iter()
        .filter(|(_, value)| {
            utopia_database::value::as_opaque(value, crate::database::project_keys::WITHHELD).is_some()
        })
        .map(|(key, _)| match key.to_owned() {
            ArrayKey::Str(key) => String::from_utf8_lossy(key.as_bytes()).into_owned(),
            ArrayKey::Int(key) => key.to_string(),
        })
        .collect();
    for key in withheld {
        data.remove(&key);
    }
    (model.filter)(&mut data);
    let mut out = Content::with_capacity(model.rules.len() + attributes.len());
    for rule in model.rules {
        if !data.is_set(rule.key) {
            if !rule.required {
                out.set(key(rule.key), Plain::Null);
                continue;
            }
            data.put(rule.key, rule.default.value());
        }
        let value = data.get(rule.key).cloned().unwrap_or(Value::Null);
        let mut rendered = if rule.array {
            let Value::Array(items) = &value else {
                return Err(Error::internal(format!("{} must be an array of type {}", rule.key, rule.kind)));
            };
            let mut list = Content::with_capacity(items.len());
            for (index, item) in items.iter() {
                let item = match (rule.model, item) {
                    (Some(nested), Value::Ext(Ext::Document(item))) => {
                        Plain::Array(output(nested, item, sensitive, &[])?)
                    }
                    (Some(nested), Value::Array(item)) => {
                        let item = Document::new(item.clone()).map_err(Error::from)?;
                        Plain::Array(output(nested, &item, sensitive, &[])?)
                    }
                    _ => to_plain(item),
                };
                list.set(index.to_owned(), item);
            }
            Plain::Array(list)
        } else {
            match (rule.model, &value) {
                (Some(nested), Value::Ext(Ext::Document(item))) => Plain::Array(output(nested, item, sensitive, &[])?),
                _ => to_plain(&value),
            }
        };
        if rule.sensitive && !sensitive {
            rendered = Plain::from("");
        }
        if rule.kind == "datetime" {
            rendered = match rendered {
                Plain::Array(items) if rule.array => Plain::Array(items.map_values(|_, v| format_datetime(v.clone()))),
                other => format_datetime(other),
            };
        }
        out.set(key(rule.key), rendered);
    }
    for attribute in attributes {
        let value = match data.get(attribute.key) {
            Some(value) => to_plain(value),
            None => Plain::from_json(&attribute.default),
        };
        out.set(key(attribute.key), value);
    }
    Ok(out)
}

/// A list model's content (`BaseList`): `total`, then the rendered items under the model's key.
pub fn list_content<K>(model: &Model<K>, total: i64, items: Vec<Plain>) -> Content {
    let mut content = Content::new();
    content.set(key("total"), Plain::Int(total));
    content.set(key(model.list_key), Plain::Array(Content::from_list(items)));
    content
}

/// Borrow the ordered PHP fields without converting through a JSON map. An
/// empty model is an object, while an empty nested PHP array remains a list.
struct Fields<'a> {
    content: &'a Content,
    object: bool,
    depth: i64,
}

impl Serialize for Fields<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        if self.depth > DEFAULT_DEPTH {
            return Err(S::Error::custom(ErrorCode::Depth.message()));
        }
        let item = |value| FieldValue(value, self.depth);
        if !self.object && self.content.is_list() {
            return serializer.collect_seq(self.content.values().map(item));
        }
        let mut map = serializer.serialize_map(None)?;
        for (key, value) in self.content.iter() {
            match key {
                KeyRef::Int(index) => map.serialize_entry(&index, &item(value))?,
                // stdClass hides protected and private properties.
                KeyRef::Str([0, ..]) if self.object => continue,
                KeyRef::Str(bytes) => {
                    let name = std::str::from_utf8(bytes).map_err(|_| S::Error::custom(ErrorCode::Utf8.message()))?;
                    map.serialize_entry(name, &item(value))?;
                }
            }
        }
        map.end()
    }
}

struct FieldValue<'a>(&'a Plain, i64);

impl Serialize for FieldValue<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self.0 {
            Plain::Null => serializer.serialize_none(),
            Plain::Bool(value) => serializer.serialize_bool(*value),
            Plain::Int(value) => serializer.serialize_i64(*value),
            Plain::Float(value) if value.is_finite() => serializer.serialize_f64(*value),
            Plain::Float(_) => Err(S::Error::custom(ErrorCode::InfOrNan.message())),
            Plain::Str(value) => {
                let text =
                    std::str::from_utf8(value.as_bytes()).map_err(|_| S::Error::custom(ErrorCode::Utf8.message()))?;
                serializer.serialize_str(text)
            }
            Plain::Array(content) | Plain::Object(content) => {
                Fields { content, object: matches!(self.0, Plain::Object(_)), depth: self.1 + 1 }.serialize(serializer)
            }
            Plain::Ext(never) => match *never {},
        }
    }
}

pub fn json(content: &Content) -> Result<Response> {
    let model = Fields { content, object: content.is_empty(), depth: 1 };
    let body = super::encode(&model).map_err(|error| Error::internal(format!("Failed to parse response: {error}")))?;
    Ok(Response::json_bytes(StatusCode::OK, body))
}

#[cfg(test)]
mod tests {
    use utopia_database::value::Opaque;

    use super::*;
    use crate::database::project_keys::WITHHELD;

    const KEY: Model = Model {
        kind: (),
        list_key: "keys",
        rules: &[rule("$id", "string", Default::Str("")), rule("secret", "string", Default::Str(""))],
        filter: unfiltered,
    };
    const WEBHOOK: Model = Model {
        kind: (),
        list_key: "webhooks",
        rules: &[optional(rule("httpPass", "string", Default::Str("")))],
        filter: unfiltered,
    };
    const PROJECT: Model = Model {
        kind: (),
        list_key: "projects",
        rules: &[
            Rule { model: Some(&KEY), ..array(rule("keys", "key", Default::List)) },
            rule("webhook", "webhook", Default::Null),
        ],
        filter: unfiltered,
    };

    #[test]
    fn a_withheld_value_is_never_output() {
        let stored = r#"{"data":"c2VjcmV0","iv":"00","tag":"00","key":"42:1"}"#;
        let withheld = || Opaque::wrap(WITHHELD, Value::from(stored));
        let key = |id: &str, secret: Value| {
            let mut key = Document::default();
            key.put("$id", Value::from(id));
            key.put("secret", secret);
            Value::from(key)
        };
        let mut webhook = Document::default();
        webhook.put("httpPass", withheld());
        let mut project = Document::default();
        project.put("keys", utopia_database::value::list([key("good", Value::from("s3cret")), key("bad", withheld())]));
        project.put("webhook", Value::from(webhook.clone()));

        // A required rule's default stands in, an optional rule's null.
        let rendered =
            output(&KEY, utopia_database::value::as_document(&key("bad", withheld())).unwrap(), true, &[]).unwrap();
        assert_eq!(rendered.get_str("secret"), Some(&Plain::from("")));
        let rendered = output(&WEBHOOK, &webhook, true, &[]).unwrap();
        assert_eq!(rendered.get_str("httpPass"), Some(&Plain::Null));

        // Nested in another model, as a project's keys are, it is dropped too.
        let rendered = output(&PROJECT, &project, true, &[]).unwrap();
        let body = String::from_utf8_lossy(&php_std::serialize::serialize(&Plain::Array(rendered))).into_owned();
        assert!(body.contains("s3cret"), "{body}");
        assert!(!body.contains("c2VjcmV0"), "{body}");
    }
}
