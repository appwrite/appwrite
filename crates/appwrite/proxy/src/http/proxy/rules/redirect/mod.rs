pub mod create;
pub mod update;

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use serde_json::{Value, json};
use utopia_validators::object::{Url, WhiteList};

struct RedirectUrl;

impl Parameter for RedirectUrl {
    fn metadata(&self) -> Value {
        json!({"validator":"URL","default":null})
    }
}

impl Input for RedirectUrl {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &Url::default())
    }
}

struct StatusCode;

impl Parameter for StatusCode {
    fn metadata(&self) -> Value {
        json!({
            "validator":"WhiteList","strict":false,"values":[301,302,307,308],"default":null,"enum":{"name":"StatusCode","map":{"301":"MovedPermanently","302":"Found","307":"TemporaryRedirect","308":"PermanentRedirect"}}
        })
    }
}

impl Input for StatusCode {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let code = context.required_str(name, &WhiteList::new(&["301", "302", "307", "308"]))?;
        Ok(utopia_database::value::to_long(&utopia_database::Value::from(code.as_str())))
    }
}

struct ResourceType;

impl Parameter for ResourceType {
    fn metadata(&self) -> Value {
        json!({
            "validator":"WhiteList","strict":false,"values":["site","function"],"default":"","enum":{"name":"ProxyResourceType","map":{"site":"Site","function":"Function"}}
        })
    }
}

impl Input for ResourceType {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::new(&["site", "function"]))
    }
}
