use crate::http::project::Field;
use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use serde_json::Value;
use utopia_validators::object::{ArrayList, Domain, Nullable, Range, Text, Url, WhiteList};

pub(super) struct ProviderText(pub Field);

impl Parameter for ProviderText {
    fn metadata(&self) -> Value {
        self.0.metadata()
    }
}

impl Input for ProviderText {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let name = match (&self.0, context.param(name)) {
            (Field::TokenUrl, None) if context.param("tokenUrl").is_some() => "tokenUrl",
            (Field::UserInfoUrl, None) if context.param("userInfoUrl").is_some() => "userInfoUrl",
            _ => name,
        };
        let value = match self.0 {
            Field::Url | Field::TokenUrl | Field::UserInfoUrl => {
                context.optional(name, Value::Null, &Nullable(Url { allow_empty: true, ..Url::default() }))?
            }
            Field::Domain => {
                context.optional(name, Value::Null, &Nullable(Domain { allow_empty: true, ..Domain::default() }))?
            }
            _ => {
                let max = self.metadata()["max"].as_u64().unwrap_or(256);
                context.optional(name, Value::Null, &Nullable(Text::with_min(max as usize, 0)))?
            }
        };
        Ok(if value.is_null() { None } else { php_std::value::to_string(&value) })
    }
}

pub(super) struct ProviderList(pub Field);

impl Parameter for ProviderList {
    fn metadata(&self) -> Value {
        self.0.metadata()
    }
}

impl Input for ProviderList {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let metadata = self.metadata();
        let max = metadata["arrayMax"].as_u64().unwrap_or_default() as usize;
        let value = if let Some(values) = metadata["values"].as_array() {
            let allowed: Vec<_> = values.iter().filter_map(Value::as_str).collect();
            context.optional(name, Value::Null, &Nullable(ArrayList::new(WhiteList::strict(&allowed), max)))?
        } else {
            context.optional(name, Value::Null, &Nullable(ArrayList::new(Text::with_min(256, 0), max)))?
        };
        Ok(value.as_array().map(|values| values.iter().filter_map(php_std::value::to_string).collect()))
    }
}

pub(super) struct MaxAge;

impl Parameter for MaxAge {
    fn metadata(&self) -> Value {
        Field::MaxAge.metadata()
    }
}

impl Input for MaxAge {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Range::new(0, i64::MAX)))?;
        Ok(Range::value(&value))
    }
}
