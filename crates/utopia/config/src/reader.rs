//! Reading fields out of sources, and what went wrong with each.

use std::fmt;
use std::str::FromStr;

use utopia_validators::{Input, Validator};

use crate::{Config, Key, Source, Value};

/// One thing wrong with the configuration.
///
/// It never quotes the value it refused: that may be a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// What it is about: `_APP_REDIS_PORT (environment)`, `redis.port (worker.yaml)`, the names
    /// a missing field can be set under, or a file that could not be read.
    pub key: String,
    /// What is wrong: the validator's description, `Value is required`, or why a file failed.
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.key, self.message)
    }
}

/// Everything wrong with the configuration, so one start reports all of it.
///
/// PHP: `Utopia\Config\Exception\Load`, which reports the first problem only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errors(Vec<Error>);

impl Errors {
    /// Each problem, in the order the fields were read.
    pub fn iter(&self) -> impl Iterator<Item = &Error> {
        self.0.iter()
    }
}

/// `Invalid configuration: ` and each problem, separated by `; `, on one line for a log.
impl fmt::Display for Errors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Invalid configuration")?;
        for (index, error) in self.0.iter().enumerate() {
            write!(f, "{} {error}", if index == 0 { ":" } else { ";" })?;
        }
        Ok(())
    }
}

impl std::error::Error for Errors {}

/// Reads the fields of a [`Config`] from its sources, keeping every problem it meets.
///
/// `#[derive(Config)]` writes the calls. A `None` from a method means the problem was recorded:
/// read every field before giving up, so they are all reported.
pub struct Reader<'a> {
    sources: &'a [&'a dyn Source],
    /// The `path` of each nested config being read, outermost first.
    prefix: Vec<String>,
    errors: Vec<Error>,
}

impl<'a> Reader<'a> {
    /// A reader over `sources`, the last of which wins.
    pub fn new(sources: &'a [&'a dyn Source]) -> Self {
        Self { sources, prefix: Vec::new(), errors: sources.iter().filter_map(|source| source.error()).collect() }
    }

    /// A field that may be left out: `Some(None)` when no source holds it.
    ///
    /// `rule` turns the value into the field's type or says why it cannot: [`check`] with a
    /// validator, [`parse`] without one, either inside [`list`] for a `Vec`.
    pub fn optional<T>(&mut self, key: Key<'_>, rule: impl Fn(&Value) -> Result<T, String>) -> Option<Option<T>> {
        let path = self.path(key.path);
        let key = Key { env: key.env, path: path.as_deref() };
        let Some(found) = self.sources.iter().rev().find_map(|source| source.get(&key)) else {
            return Some(None);
        };
        match rule(found.value) {
            Ok(value) => Some(Some(value)),
            Err(message) => {
                self.errors.push(Error { key: found.origin, message });
                None
            }
        }
    }

    /// A field that must be set.
    pub fn required<T>(&mut self, key: Key<'_>, rule: impl Fn(&Value) -> Result<T, String>) -> Option<T> {
        let value = self.optional(key, rule)?;
        if value.is_none() {
            let path = self.path(key.path);
            let names: Vec<&str> = key.env.iter().copied().chain(path.as_deref()).collect();
            self.errors.push(Error { key: names.join(", "), message: "Value is required".to_string() });
        }
        value
    }

    /// A field that is a config of its own. Its paths are read under `path`, when it has one;
    /// its environment variables keep their names.
    pub fn nested<T: Config>(&mut self, path: Option<&str>) -> Option<T> {
        self.prefix.extend(path.map(str::to_string));
        let config = T::read(self);
        if path.is_some() {
            self.prefix.pop();
        }
        config
    }

    /// The config that was read, or everything that was wrong.
    pub fn finish<T>(self, config: Option<T>) -> Result<T, Errors> {
        match config {
            Some(config) if self.errors.is_empty() => Ok(config),
            _ => Err(Errors(self.errors)),
        }
    }

    /// `path` under the nested configs being read.
    fn path(&self, path: Option<&str>) -> Option<String> {
        let path = path?;
        Some(self.prefix.iter().map(String::as_str).chain([path]).collect::<Vec<_>>().join("."))
    }
}

/// The rule of a field with a validator: the value must pass it, and what it returns becomes
/// the field. The validator's description is the error.
///
/// The field's type is the validator's output or one that converts from it: a `u64` from
/// [`Range`](utopia_validators::Range)'s `i64`, a [`Secret`](crate::Secret) from a `String`.
pub fn check<V: Validator, T>(validator: V) -> impl Fn(&Value) -> Result<T, String>
where
    T: TryFrom<V::Output>,
    T::Error: fmt::Display,
{
    move |value| {
        let input = match value {
            Value::Null => Input::Null,
            Value::Bool(b) => Input::Bool(*b),
            Value::Int(i) => Input::Int(*i),
            Value::Float(f) => Input::Float(*f),
            Value::Str(s) => Input::Str(s.as_bytes()),
            _ => Input::Other,
        };
        let output = validator.validate(input).ok_or_else(|| validator.description())?;
        T::try_from(output).map_err(|error| error.to_string())
    }
}

/// The rule of a field without a validator: the value's text, parsed by the field's type.
/// A YAML `6379` and an environment's `"6379"` are the same text.
pub fn parse<T: FromStr>(value: &Value) -> Result<T, String>
where
    T::Err: fmt::Display,
{
    let text = match value {
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Str(s) => s.as_str().ok_or("Value must be valid UTF-8")?.to_string(),
        _ => return Err("Value must be a string, a number or a boolean".to_string()),
    };
    text.parse().map_err(|error: T::Err| error.to_string())
}

/// The rule of a `Vec` field: `rule` for each item of a YAML sequence, or of text split on
/// commas, which is how an environment variable holds a list. Any other scalar is a list of
/// that one item, so a YAML `5` reads as an environment's `"5"` does.
pub fn list<T>(rule: impl Fn(&Value) -> Result<T, String>) -> impl Fn(&Value) -> Result<Vec<T>, String> {
    move |value| {
        let item =
            |(index, item): (usize, &Value)| rule(item).map_err(|message| format!("Item {}: {message}", index + 1));
        match value {
            Value::Array(items) if items.is_list() => items.values().enumerate().map(item).collect(),
            Value::Array(_) => Err("Value must be a list".to_string()),
            Value::Str(text) => {
                let items: Vec<Value> = text
                    .as_bytes()
                    .split(|byte| *byte == b',')
                    .map(|item| Value::Str(item.trim_ascii().into()))
                    .collect();
                items.iter().enumerate().map(item).collect()
            }
            scalar => Ok(vec![rule(scalar)?]),
        }
    }
}
