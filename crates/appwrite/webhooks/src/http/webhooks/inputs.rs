use std::sync::OnceLock;

use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value, json};
use utopia_validators::object::{ArrayList, Boolean, Multiple, Nullable, Text, Type, Validator};

pub(super) struct Url;

struct PublicDomain(bool);

impl Validator for PublicDomain {
    fn description(&self) -> String {
        "Value must be a public domain".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let allowed: &[&str] = if self.0 { &["request-catcher-sms", "request-catcher-webhook"] } else { &[] };
        value.as_str().is_some_and(|url| utopia_domains::validator::public_domain(url, allowed))
    }
}

impl Parameter for Url {
    fn metadata(&self) -> Value {
        json!({"validator":"PublicURL","schemes":["http","https"],"default":"","example":"https://example.com/webhook"})
    }
}

impl Input for Url {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let url = utopia_validators::object::Url {
            allowed_schemes: vec!["http".into(), "https".into()],
            ..Default::default()
        };
        let public = PublicDomain(context.state.config.development);
        context.required_str(name, &Multiple::with_type(vec![Box::new(url), Box::new(public)], Type::String))
    }
}

pub(super) struct Events;
struct Event(&'static Value);

impl Validator for Event {
    fn description(&self) -> String {
        "Event is not valid.".into()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let Some(pattern) = value.as_str() else { return false };
        let parts: Vec<_> = pattern.split('.').collect();
        let present = |s: &&str| !s.is_empty() && *s != "0";
        if !(2..=7).contains(&parts.len()) || !present(&parts[0]) || !present(&parts[1]) {
            return false;
        }
        let Some(mut actions) = self.0.get(parts[0]) else { return false };
        let mut index = 2;
        if parts.len() > 3 && actions["$resource"] == true && actions[parts[2]]["$resource"] == true {
            if !present(&parts[3]) {
                return false;
            }
            actions = &actions[parts[2]];
            index = 4;
            if parts.len() > 5 && actions[parts[4]]["$resource"] == true {
                actions = &actions[parts[4]];
                index = 6;
            }
        }
        if let Some(action) = parts.get(index).filter(|s| present(s)) {
            let Some(attributes) = actions.get(*action) else { return false };
            if parts.len() == index + 2 && present(&parts[index + 1]) {
                return attributes.get(parts[index + 1]).is_some();
            }
        }
        true
    }
}

impl Parameter for Events {
    fn metadata(&self) -> Value {
        json!({"validator":"Event","arrayMax":100,"default":null,"example":r#"["users.*.create"]"#})
    }
}

impl Input for Events {
    type Output = Vec<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        static CATALOG: OnceLock<Option<Value>> = OnceLock::new();
        let events = CATALOG
            .get_or_init(|| {
                let events = std::fs::read(context.state.config.asset("app/config/events.json"))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                    .filter(|value| value.as_object().is_some_and(|events| !events.is_empty()));
                if events.is_none() {
                    tracing::error!("Cannot load the webhook event catalog app/config/events.json");
                }
                events
            })
            .as_ref()
            .ok_or_else(|| Error::internal("Cannot load app/config/events.json"))?;
        let items = context
            .required(name, &ArrayList::new(Event(events), appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE))?;
        let values = match items {
            Value::Array(values) => values,
            Value::Object(object) => object.into_values().collect(),
            _ => return Err(Error::new(ErrorType::GeneralArgumentInvalid)),
        };
        Ok(values.iter().filter_map(Value::as_str).map(str::to_owned).collect())
    }
}

pub(super) struct Toggle(pub bool);
impl Parameter for Toggle {
    fn metadata(&self) -> Value {
        json!({"validator":"Boolean","loose":false,"default":self.0,"optional":true})
    }
}
impl Input for Toggle {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(Boolean::to_php_bool(&context.optional(name, self.0.into(), &Boolean::STRICT)?))
    }
}

pub(super) struct OptionalToggle(pub bool);
impl Parameter for OptionalToggle {
    fn metadata(&self) -> Value {
        let mut metadata = Toggle(self.0).metadata();
        metadata["default"] = Value::Null;
        metadata["nullable"] = true.into();
        metadata
    }
}
impl Input for OptionalToggle {
    type Output = Option<bool>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Boolean::STRICT))?;
        Ok((!value.is_null()).then(|| Boolean::to_php_bool(&value)))
    }
}

pub(super) struct Password;
impl Parameter for Password {
    fn metadata(&self) -> Value {
        json!({"validator":"PasswordFormat","max":2048,"min":1,"optional":true,"default":""})
    }
}
impl Input for Password {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::new(2048))?.unwrap_or_default())
    }
}

pub(super) struct Description;
impl Parameter for Description {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","min":0,"max":1024,"optional":true,"default":""})
    }
}
impl Input for Description {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(1024, 0))?.unwrap_or_default())
    }
}

pub(super) struct OptionalText(pub TextKind);

pub(super) enum TextKind {
    Username,
    Password,
    Description,
}
impl Parameter for OptionalText {
    fn metadata(&self) -> Value {
        let mut metadata = match self.0 {
            TextKind::Username => appwrite_core::platform::params::Text(255, "").metadata(),
            TextKind::Password => Password.metadata(),
            TextKind::Description => Description.metadata(),
        };
        metadata["default"] = Value::Null;
        metadata["nullable"] = true.into();
        metadata
    }
}
impl Input for OptionalText {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let text = match self.0 {
            TextKind::Username => Text::new(255),
            TextKind::Password => Text::new(2048),
            TextKind::Description => Text::with_min(1024, 0),
        };
        Ok(context.optional(name, Value::Null, &Nullable(text))?.as_str().map(str::to_owned))
    }
}

pub(super) struct SecretKey;
impl Parameter for SecretKey {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","min":8,"max":256,"nullable":true,"optional":true,"default":null})
    }
}
impl Input for SecretKey {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(context.optional(name, Value::Null, &Nullable(Text::with_min(256, 8)))?.as_str().map(str::to_owned))
    }
}
