use indexmap::IndexMap;

use crate::{Error, Result};

/// The `--name=value` arguments of a command.
pub struct Options(IndexMap<String, String>);

impl Options {
    /// Options without a value are left out.
    pub fn parse(arguments: impl Iterator<Item = String>) -> Result<Self> {
        let mut options = IndexMap::new();
        for argument in arguments {
            let Some((name, value)) = argument.strip_prefix("--").unwrap_or(&argument).split_once('=') else {
                continue;
            };
            if options.insert(name.to_owned(), value.to_owned()).is_some() {
                return Err(Error::Message(format!("Invalid {name}: given more than once")));
            }
        }
        Ok(Self(options))
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    /// A text of at most `length` characters.
    pub fn text(&self, name: &str, length: usize) -> Result<Option<String>> {
        match self.get(name) {
            Some(value) if value.chars().count() > length => Err(Error::Message(format!(
                "Invalid {name}: Value must be a valid string and at least 1 chars and no longer than {length} chars"
            ))),
            value => Ok(value.map(str::to_owned)),
        }
    }

    /// One of a few values.
    pub fn choice(&self, name: &str, choices: &[&str]) -> Result<Option<&str>> {
        match self.get(name) {
            Some(value) if !value.is_empty() && !choices.contains(&value) => {
                Err(Error::Message(format!("Invalid {name}: Value must be one of ({})", choices.join(", "))))
            }
            value => Ok(value),
        }
    }
}
