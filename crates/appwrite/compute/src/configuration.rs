//! SDK parameters for the PHP-served Function and Site configuration writes.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub enum Field {
    Id,
    Name,
    Text(usize),
    TemplateText,
    Directory,
    TemplateDirectory,
    Flag(bool),
    Runtime,
    UpdatedRuntime,
    BuildRuntime,
    UpdatedBuildRuntime,
    Framework,
    FunctionFramework,
    Adapter,
    Roles,
    Events,
    Schedule,
    FunctionTimeout,
    SiteTimeout,
    Scopes,
    Patterns,
    Specification(&'static str),
    Retention,
    Interval,
}

/// A null update keeps the existing value. Some optional inputs instead default to an empty string.
pub struct Nullable(pub Field);

impl Parameter for Nullable {
    fn metadata(&self) -> Value {
        let mut field = self.0.metadata();
        field["default"] = Value::Null;
        field["nullable"] = Value::Bool(true);
        field
    }
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        let mut field = match self {
            Self::Id => json!({"validator":"CustomId","default":"","injections":["dbForProject"]}),
            Self::Name => json!({"validator":"Text","max":128,"default":""}),
            Self::Text(max) => json!({"validator":"Text","max":max,"min":0,"default":""}),
            Self::TemplateText => json!({"validator":"Text","max":128,"min":0,"default":"","deprecated":true}),
            Self::Directory => json!({"validator":"Directory","max":128,"default":""}),
            Self::TemplateDirectory => json!({"validator":"Directory","max":128,"default":"","deprecated":true}),
            Self::Flag(default) => json!({"validator":"Boolean","default":default,"loose":false}),
            Self::Runtime | Self::UpdatedRuntime => {
                json!({"validator":"ComputeRuntime","default":"","enum":{"name":"Runtime"}})
            }
            Self::BuildRuntime | Self::UpdatedBuildRuntime => {
                json!({"validator":"ComputeRuntime","default":"","enum":{"name":"BuildRuntime"}})
            }
            Self::Framework => json!({"validator":"SiteFramework","default":"","enum":{"name":"Framework"}}),
            Self::FunctionFramework => json!({"validator":"FunctionFramework","default":""}),
            Self::Adapter => {
                json!({"validator":"WhiteList","values":["static","ssr"],"strict":false,"default":"","enum":{"name":"Adapter"}})
            }
            Self::Roles => json!({"validator":"SubscriptionRoles","max":100,"default":[]}),
            Self::Events => json!({"validator":"FunctionEvent","arrayMax":100,"default":[]}),
            Self::Schedule => json!({"validator":"Cron","default":""}),
            Self::FunctionTimeout => json!({"validator":"FunctionTimeout","default":15}),
            Self::SiteTimeout => json!({"validator":"SiteTimeout","default":30}),
            Self::Scopes => {
                json!({"validator":"ProjectScopes","strict":true,"arrayMax":200,"default":[],"enum":{"name":"ProjectKeyScopes"}})
            }
            Self::Patterns => json!({"validator":"Text","max":128,"arrayMax":100,"default":[]}),
            Self::Specification(plan_key) => json!({
                "validator":"ComputeSpecification","planKey":plan_key,"injections":["plan"],
                "default":{},"example":"s-1vcpu-512mb"
            }),
            Self::Retention => json!({"validator":"Range","min":0,"max":36500,"default":0}),
            Self::Interval => json!({"validator":"Range","min":0,"max":i32::MAX,"default":0}),
        };
        if !matches!(self, Self::Id | Self::Name | Self::Runtime | Self::BuildRuntime | Self::Framework) {
            field["optional"] = Value::Bool(true);
        }
        field
    }
}
