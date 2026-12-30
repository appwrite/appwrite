//! Typed application configuration: a struct loaded from environment variables and YAML files,
//! each field checked by a Utopia validator.
//!
//! A service declares its configuration as a struct that derives [`Config`]. Each field names
//! where it is read from, an environment variable (`env`), a place in a file (`path`) or both,
//! and optionally the [`Validator`](utopia_validators::Validator) its value must pass.
//! [`Config::load`] reads every field from a list of sources and returns the struct, or every
//! problem it found at once. Sources are layered: for each field, the last source that holds it
//! wins. A validator returns the value in its type, so the struct holds a `u16`, not a string
//! known to be a port.
//!
//! ```
//! use utopia_config::{Config, Environment};
//! use utopia_validators::{Port, Text};
//!
//! #[derive(Config)]
//! struct Redis {
//!     #[key(env = "_APP_REDIS_HOST", path = "redis.host", Text::new(253), default = "redis")]
//!     host: String,
//!     #[key(env = "_APP_REDIS_PORT", path = "redis.port", Port, default = 6379)]
//!     port: u16,
//! }
//!
//! let environment = Environment::from_iter([("_APP_REDIS_PORT", "6380")]);
//! let redis = Redis::load(&[&environment])?;
//!
//! assert_eq!((redis.host.as_str(), redis.port), ("redis", 6380));
//! # Ok::<(), utopia_config::Errors>(())
//! ```
//!
//! ```php
//! use Utopia\Config\Attribute\Key;
//! use Utopia\Config\Config;
//! use Utopia\Config\Parser\None;
//! use Utopia\Config\Source\Environment;
//! use Utopia\Validator\Port;
//! use Utopia\Validator\Text;
//!
//! class Redis
//! {
//!     #[Key('_APP_REDIS_HOST', new Text(253), required: false)]
//!     public string $host = 'redis';
//!
//!     #[Key('_APP_REDIS_PORT', new Port(), required: false)]
//!     public int $port = 6379;
//! }
//!
//! $redis = Config::load(new Environment(), new None(), Redis::class);
//! ```
//!
//! # PHP
//!
//! This crate replaces `utopia-php/config` (`packages/config`) in Rust services.
//!
//! It differs in three ways. A field has a key per kind of source, since an environment's names
//! are flat and a file is a tree. Sources are layered, a later one overriding an earlier one
//! field by field, where PHP loads a class from one source. And a validator returns the value in
//! its type, so the struct holds a `u16`, not a string known to be a port.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

mod reader;
mod secret;
mod source;

/// A value as a source holds it: text from the environment, any YAML value from a file.
pub use php_std::Value;
pub use reader::{Error, Errors, Reader, check, list, parse};
pub use secret::Secret;
pub use source::{Environment, File, Found, Key, Parser, Source, Yaml};
/// Implements [`Config`] for a struct with named fields.
/// Use `#[config(crate = path)]` on the struct when deriving through a re-export.
///
/// Each field has one attribute:
///
/// - `#[key(env = "NAME", path = "a.b", Validator, default = value)]`: a value. At least one of
///   `env` and `path`; `env = ["FIRST", "SECOND"]` reads the first variable that is set. Without
///   a validator the value's text is parsed with the field's `FromStr`. An `Option` field may be
///   left out, a field with a `default` falls back to it, and any other field is required. A
///   `Vec` field is a YAML sequence, or text split on commas.
/// - `#[config]`: a field that is itself a [`Config`]. Its keys are whole, as every key is:
///   nesting a struct changes neither its variables nor its paths.
pub use utopia_config_derive::Config;

/// A configuration that can be loaded from sources.
///
/// Derive it (see [`Config`](derive@Config)); `read` can also be written by hand.
pub trait Config: Sized {
    /// Reads each field from `reader`. `None` when one could not be read: the reader has
    /// recorded why.
    fn read(reader: &mut Reader<'_>) -> Option<Self>;

    /// Loads the config from `sources`, in ascending priority: for each field, the last source
    /// that holds it wins. On failure, [`Errors`] lists every problem, not only the first.
    ///
    /// PHP: `Config::load($source, $parser, $className)`.
    fn load(sources: &[&dyn Source]) -> Result<Self, Errors> {
        let mut reader = Reader::new(sources);
        let config = Self::read(&mut reader);
        reader.finish(config)
    }
}
