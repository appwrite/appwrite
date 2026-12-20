//! Environment variables shared by Functions and Sites.
use appwrite_core::database::documents::{is_text, sequence_text};
use appwrite_core::platform::params::Parameter;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value, json};
use utopia_database::{Database, Document};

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

/// Match the parent's internal sequence and type before rendering the variable.
pub async fn get(db: &Database, owner: &Document, resource_type: &str, id: &str) -> Result<Document> {
    let variable = db.get_document("variables", id, Vec::new(), false).await?;
    if variable.is_empty()
        || !is_text(&variable, "resourceInternalId", &sequence_text(owner))
        || !is_text(&variable, "resourceType", resource_type)
    {
        return Err(Error::new(ErrorType::VariableNotFound));
    }
    Ok(variable)
}
