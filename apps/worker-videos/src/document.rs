//! Reading a document's attributes the way PHP casts them.

use serde_json::{Map, Value as Json};
use utopia_database::Document;
use utopia_database::value::{Value, to_text};

/// Attributes read with a cast: a missing or null one is the type's empty value.
pub trait Attributes {
    /// `(string) $document->getAttribute($key, '')`.
    fn text(&self, key: &str) -> String;

    /// `(int) $document->getAttribute($key, 0)`.
    fn integer(&self, key: &str) -> i64;

    /// Whether the attribute is `true`, or a number other than 0.
    fn flag(&self, key: &str) -> bool;

    /// `(string) $document->getSequence()`.
    fn internal_id(&self) -> String;

    /// The document as JSON, as `getArrayCopy()` is encoded.
    fn json(&self) -> Map<String, Json>;
}

impl Attributes for Document {
    fn text(&self, key: &str) -> String {
        self.get(key).map(to_text).unwrap_or_default()
    }

    fn integer(&self, key: &str) -> i64 {
        match self.get(key) {
            Some(Value::Int(number)) => *number,
            #[expect(clippy::cast_possible_truncation, reason = "PHP truncates the same way")]
            Some(Value::Float(number)) => *number as i64,
            Some(Value::Bool(flag)) => i64::from(*flag),
            Some(value) => to_text(value).trim().parse().unwrap_or(0),
            None => 0,
        }
    }

    fn flag(&self, key: &str) -> bool {
        self.integer(key) != 0
    }

    fn internal_id(&self) -> String {
        self.sequence().map(to_text).unwrap_or_default()
    }

    fn json(&self) -> Map<String, Json> {
        let copy = php_std::Value::Array(self.plain_copy());
        let encoded = php_std::json::encode(&copy, php_std::json::Flags::NONE, 512).unwrap_or_default();
        match serde_json::from_str(&encoded) {
            Ok(Json::Object(fields)) => fields,
            _ => Map::new(),
        }
    }
}

/// A count as an attribute holds it.
pub fn whole(count: impl TryInto<i64>) -> i64 {
    count.try_into().unwrap_or(i64::MAX)
}

/// `value` as an attribute holds it.
pub fn value(value: &Json) -> Result<Value, String> {
    let text = value.to_string();
    php_std::json::decode_ext(text.as_bytes(), Some(true), 512, php_std::json::Flags::NONE)
        .map_err(|error| error.to_string())
}

/// The document a queue message carries as `value`, empty when it carries none.
pub fn from_json(value: Option<&Json>) -> Result<Document, String> {
    let Some(value @ Json::Object(_)) = value else {
        return Ok(Document::empty());
    };
    match self::value(value).map_err(|error| format!("Invalid document in the message: {error}"))? {
        Value::Array(fields) => Document::new(fields).map_err(|error| error.to_string()),
        _ => Ok(Document::empty()),
    }
}

/// A document of `pairs`, for a sparse update or a new row.
pub fn of<const N: usize>(pairs: [(&'static str, Value); N]) -> Result<Document, utopia_database::Error> {
    Document::from_pairs(pairs)
}
