//! SDK parameters shared by the PHP-served Functions and Sites variable writes.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub enum VariableField {
    Id,
    Key,
    Value,
    Secret,
    Description,
    UpdatedKey,
    UpdatedValue,
    UpdatedSecret,
    UpdatedDescription,
}

impl Parameter for VariableField {
    fn metadata(&self) -> Value {
        match self {
            Self::Id => json!({"validator":"CustomId","default":"","injections":["dbForProject"]}),
            Self::Key => json!({"validator":"VariableKey","default":null,"max":255}),
            Self::Value => json!({"validator":"Text","default":null,"max":8192,"min":0}),
            Self::Secret => json!({"validator":"Boolean","default":true,"optional":true,"loose":false}),
            Self::Description => json!({"validator":"Text","default":"","optional":true,"max":1024,"min":0}),
            Self::UpdatedKey => {
                json!({"validator":"VariableKey","default":null,"optional":true,"nullable":true,"max":255})
            }
            Self::UpdatedValue => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":8192,"min":0})
            }
            Self::UpdatedSecret => {
                json!({"validator":"Boolean","default":null,"optional":true,"nullable":true,"loose":false})
            }
            Self::UpdatedDescription => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":1024,"min":0})
            }
        }
    }
}
