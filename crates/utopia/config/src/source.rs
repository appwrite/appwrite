//! Where values come from: the environment, and files.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;

use php_std::types::KeyRef;

use crate::{Error, Value};

/// Where one field is read from: environment variables have flat names, a file is a tree.
///
/// A field without one of the two cannot be set from that kind of source: a secret with no
/// `path` stays out of files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key<'a> {
    /// The environment variables that hold the field. The first one that is set wins.
    pub env: &'a [&'a str],
    /// The field's place in a file, from the file's root, its keys joined by dots: `redis.host`.
    pub path: Option<&'a str>,
}

/// A value a source holds for a key.
#[derive(Debug, Clone, PartialEq)]
pub struct Found<'a> {
    /// The value, as the source holds it: text from the environment, any YAML value from a file.
    pub value: &'a Value,
    /// Where it was found, for an error about it: `_APP_REDIS_PORT (environment)`.
    pub origin: String,
}

/// A place configuration is read from.
///
/// PHP: `Utopia\Config\Source`.
pub trait Source {
    /// The value this source holds for `key`, under the half of the key it understands.
    fn get(&self, key: &Key<'_>) -> Option<Found<'_>>;

    /// Why the source could not be read, if it could not. Loading reports it once.
    fn error(&self) -> Option<Error> {
        None
    }
}

/// The environment variables of the process, read under a key's `env` names.
///
/// A variable set to an empty string counts as not set: Compose passes every variable a
/// service names, empty when the `.env` file leaves it out.
///
/// PHP: `Utopia\Config\Source\Environment`.
///
/// ```
/// use utopia_config::{Environment, Key, Source};
///
/// let environment = Environment::from_iter([("_APP_REGION", "fra"), ("_APP_DOMAIN", "")]);
///
/// let region = environment.get(&Key { env: &["_APP_REGION"], path: None });
/// assert_eq!(region.unwrap().origin, "_APP_REGION (environment)");
/// assert!(environment.get(&Key { env: &["_APP_DOMAIN"], path: None }).is_none());
/// ```
///
/// ```php
/// use Utopia\Config\Source\Environment;
///
/// $environment = new Environment();
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Environment {
    variables: HashMap<String, Value>,
}

impl Environment {
    /// The variables of this process, as they are now.
    pub fn new() -> Self {
        std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_encoded_bytes())))
            .collect()
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self::new()
    }
}

/// Variables given as pairs instead of read from the process: a test's environment.
impl<N: Into<String>, V: Into<Vec<u8>>> FromIterator<(N, V)> for Environment {
    fn from_iter<I: IntoIterator<Item = (N, V)>>(variables: I) -> Self {
        let variables = variables
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| (name, Value::Str(value.into())))
            .collect();
        Self { variables }
    }
}

impl Source for Environment {
    fn get(&self, key: &Key<'_>) -> Option<Found<'_>> {
        key.env.iter().find_map(|name| {
            let value = self.variables.get(*name)?;
            Some(Found { value, origin: format!("{name} (environment)") })
        })
    }
}

/// What turns a file's bytes into a tree of values.
///
/// PHP: `Utopia\Config\Parser`.
pub trait Parser {
    /// The tree `input` holds: a mapping, or null for an empty file. `Err` says why not.
    fn parse(&self, input: &[u8]) -> Result<Value, String>;
}

/// YAML, as PHP's `yaml_parse()` reads it.
///
/// PHP: `Utopia\Config\Parser\YAML`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yaml;

impl Parser for Yaml {
    fn parse(&self, input: &[u8]) -> Result<Value, String> {
        // yaml_parse() refuses a file with no document; a file of comments is an empty one.
        if input.iter().all(u8::is_ascii_whitespace) {
            return Ok(Value::Null);
        }
        match php_std::yaml::parse(input) {
            Some(tree @ (Value::Array(_) | Value::Null)) => Ok(tree),
            Some(_) => Err("The file must hold a mapping".to_string()),
            None => Err("The file is not valid YAML".to_string()),
        }
    }
}

/// A file, read under a key's `path`.
///
/// PHP: `Utopia\Config\Source\File`.
///
/// ```no_run
/// use utopia_config::{File, Yaml};
///
/// let file = File::new("/etc/appwrite/worker.yaml", Yaml).optional();
/// ```
///
/// ```php
/// use Utopia\Config\Source\File;
///
/// $file = new File('/etc/appwrite/worker.yaml');
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    name: String,
    tree: Result<Value, Failure>,
}

/// Why a file has no tree.
#[derive(Debug, Clone, PartialEq)]
enum Failure {
    /// There is no such file.
    Missing,
    /// It could not be read or parsed.
    Unreadable(String),
}

impl File {
    /// Reads and parses the file at `path`. A file that cannot be read fails the load, not
    /// this call.
    pub fn new(path: impl AsRef<Path>, parser: impl Parser) -> Self {
        let path = path.as_ref();
        let tree = match std::fs::read(path) {
            Ok(input) => parser.parse(&input).map_err(Failure::Unreadable),
            Err(error) if error.kind() == ErrorKind::NotFound => Err(Failure::Missing),
            Err(error) => Err(Failure::Unreadable(error.to_string())),
        };
        Self { name: path.display().to_string(), tree }
    }

    /// A file that does not exist holds nothing, instead of failing the load.
    pub fn optional(mut self) -> Self {
        if self.tree == Err(Failure::Missing) {
            self.tree = Ok(Value::Null);
        }
        self
    }
}

impl Source for File {
    fn get(&self, key: &Key<'_>) -> Option<Found<'_>> {
        let path = key.path?;
        let mut value = self.tree.as_ref().ok()?;
        for segment in path.split('.') {
            let Value::Array(mapping) = value else {
                return None;
            };
            value = mapping.get_ref(KeyRef::normalize(segment.as_bytes()))?;
        }
        // `key:` and `key: ~` leave the field unset.
        if matches!(value, Value::Null) {
            return None;
        }
        Some(Found { value, origin: format!("{path} ({})", self.name) })
    }

    fn error(&self) -> Option<Error> {
        let message = match self.tree.as_ref().err()? {
            Failure::Missing => "The file does not exist".to_string(),
            Failure::Unreadable(message) => message.clone(),
        };
        Some(Error { key: self.name.clone(), message })
    }
}
