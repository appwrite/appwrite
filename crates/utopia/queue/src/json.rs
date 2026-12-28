//! JSON as deep as a queue carries it, every object read as it was written.

use std::borrow::Cow;
use std::fmt;

use serde::de::{Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Number, Value};

/// The levels [`read`] takes: the 512 PHP's `json_encode()` writes, and 32 for what wraps a value on
/// its way through a queue. A worker thread's 2 MiB of stack hold them.
pub const DEPTH: usize = 544;

/// `serde_json::from_slice()` for JSON nested up to [`DEPTH`] levels, where it stops at 128. JSON
/// nested deeper is refused before it is parsed, so its depth never decides how much stack it takes.
pub fn read<'a, T: Deserialize<'a>>(json: &'a [u8]) -> serde_json::Result<T> {
    serde_json::from_slice(json).or_else(|error| {
        if !error.is_syntax() {
            return Err(error);
        }
        if nesting(json) > DEPTH {
            return Err(serde_json::Error::custom(format_args!("nested deeper than {DEPTH} levels")));
        }
        let mut source = serde_json::Deserializer::from_slice(json);
        source.disable_recursion_limit();
        let value = T::deserialize(&mut source)?;
        source.end()?;
        Ok(value)
    })
}

/// [`read`] of a `Value`, each object with the keys it has.
pub fn read_value(json: &[u8]) -> serde_json::Result<Value> {
    read::<Plain>(json).map(|Plain(value)| value)
}

/// `#[serde(deserialize_with)]` of a `Value`, each object with the keys it has.
pub fn value<'de, D: Deserializer<'de>>(source: D) -> Result<Value, D::Error> {
    Plain::deserialize(source).map(|Plain(value)| value)
}

/// The most arrays and objects open at once in `json`, counted outside its strings.
pub fn nesting(json: &[u8]) -> usize {
    let (mut open, mut most, mut string, mut escaped) = (0_usize, 0, false, false);
    for byte in json {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if string => escaped = true,
            b'"' => string = !string,
            b'[' | b'{' if !string => {
                open += 1;
                most = most.max(open);
            }
            b']' | b'}' if !string => open = open.saturating_sub(1),
            _ => {}
        }
    }
    most
}

/// JSON to write into other JSON.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Text<'a> {
    /// The bytes it was written with.
    Raw(Cow<'a, RawValue>),
    /// Its value, when it cannot be kept so.
    Read(Cow<'a, Value>),
}

impl Text<'_> {
    pub fn new(json: &str) -> serde_json::Result<Self> {
        if let Ok(raw) = serde_json::from_str::<Box<RawValue>>(json) {
            return Ok(raw.into());
        }
        read::<Plain>(json.as_bytes()).map(Self::from)
    }

    /// The JSON itself.
    pub fn get(&self) -> Cow<'_, str> {
        match self {
            Self::Raw(raw) => Cow::Borrowed(raw.get()),
            Self::Read(value) => Cow::Owned(value.to_string()),
        }
    }
}

impl From<Box<RawValue>> for Text<'_> {
    fn from(raw: Box<RawValue>) -> Self {
        Self::Raw(Cow::Owned(raw))
    }
}

impl<'a> From<&'a Box<RawValue>> for Text<'a> {
    fn from(raw: &'a Box<RawValue>) -> Self {
        Self::Raw(Cow::Borrowed(raw))
    }
}

impl<'a> From<&'a RawValue> for Text<'a> {
    fn from(raw: &'a RawValue) -> Self {
        Self::Raw(Cow::Borrowed(raw))
    }
}

impl From<Plain> for Text<'_> {
    fn from(Plain(value): Plain) -> Self {
        Self::Read(Cow::Owned(value))
    }
}

impl<'a> From<&'a Self> for Text<'a> {
    fn from(text: &'a Self) -> Self {
        match text {
            Self::Raw(raw) => Self::Raw(Cow::Borrowed(raw)),
            Self::Read(value) => Self::Read(Cow::Borrowed(value)),
        }
    }
}

/// A `Value`, each object with the keys it has.
pub(crate) struct Plain(Value);

impl<'de> Deserialize<'de> for Plain {
    fn deserialize<D: Deserializer<'de>>(source: D) -> Result<Self, D::Error> {
        source.deserialize_any(Tree).map(Self)
    }
}

struct Tree;

impl<'de> Visitor<'de> for Tree {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("any valid JSON value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(Number::from_f64(value).map_or(Value::Null, Value::Number))
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_string<E>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }

    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, source: D) -> Result<Value, D::Error> {
        value(source)
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        let mut list = Vec::new();
        while let Some(Plain(item)) = items.next_element()? {
            list.push(item);
        }
        Ok(Value::Array(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some((key, Plain(member))) = members.next_entry()? {
            object.insert(key, member);
        }
        Ok(Value::Object(object))
    }
}
