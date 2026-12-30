pub mod update;

use php_std::value as php;
use serde_json::{Value, json};
use utopia_validators::object::{ArrayList, Text};

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};

pub(super) struct UserLabels;

impl UserLabels {
    const LENGTH: usize = 36;
    const MAX: usize = 1000;
}

impl Parameter for UserLabels {
    fn metadata(&self) -> Value {
        json!({"default": [], "validator": "UserLabels", "length": Self::LENGTH, "max": Self::MAX, "example": r#"["subscriber"]"#})
    }
}

impl Input for UserLabels {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let allow = Text::NUMBERS.into_iter().chain(Text::ALPHABET_UPPER).chain(Text::ALPHABET_LOWER);
        let validator = ArrayList::new(Text::new(Self::LENGTH).with_allow_list(allow), Self::MAX);
        let value = context.required(name, &validator)?;
        let mut labels = Vec::new();
        for v in php::array_values(&value) {
            let label = php::to_string(v).unwrap_or_default();
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        Ok(labels)
    }
}
