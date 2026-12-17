//! Values that must not be printed.

use std::fmt;
use std::str::FromStr;

/// A value kept out of logs: `{:?}` of it, and of a config that holds it, prints `***`.
///
/// ```
/// use utopia_config::Secret;
///
/// let password = Secret::new("hunter2".to_string());
///
/// assert_eq!(format!("{password:?}"), "***");
/// assert_eq!(password.expose(), "hunter2");
/// ```
///
/// ```php
/// // PHP has no twin: mark the parameter that takes the value #[\SensitiveParameter].
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Secret<T>(T);

impl<T> Secret<T> {
    /// `value`, kept secret.
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// The value, to use it.
    pub fn expose(&self) -> &T {
        &self.0
    }
}

impl<T> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl<T> From<T> for Secret<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

/// A default written as a string literal.
impl From<&str> for Secret<String> {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl<T: FromStr> FromStr for Secret<T> {
    type Err = T::Err;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value.parse().map(Self)
    }
}
