//! Messaging targets of a user.

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod update;

use serde_json::Value;
use utopia_database::{Database, Document};
use utopia_emails::EmailValidator;
use utopia_validators::object::Validator;

use appwrite_core::database::documents::{self, Attributes, Provider};
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::validators::Phone;
use appwrite_core::{Error, ErrorType, Result};

pub(super) async fn provider(context: &mut ActionContext<'_>, id: &str) -> Result<Option<Provider>> {
    if id.is_empty() {
        return Ok(None);
    }
    documents::get::<Provider>(&context.db()?, "providers", id).await
}

pub(super) fn validate_identifier(provider_type: &str, identifier: &str) -> Result<()> {
    let value = Value::String(identifier.to_owned());
    match provider_type {
        "email" if !EmailValidator::default().is_valid(&value) => Err(Error::new(ErrorType::GeneralInvalidEmail)),
        "sms" if !Phone::default().is_valid(&value) => Err(Error::new(ErrorType::GeneralInvalidPhone)),
        "email" | "sms" | "push" => Ok(()),
        _ => Err(Error::new(ErrorType::ProviderIncorrectType)),
    }
}

/// The target `target_id` of the user, or `user_target_not_found`.
pub(super) async fn owned_target(db: &Database, user_id: &str, target_id: &str) -> Result<Document> {
    let target = db.get_document("targets", target_id, Vec::new(), false).await?;
    if target.is_empty() || target.string("userId").as_deref() != Some(user_id) {
        return Err(Error::new(ErrorType::UserTargetNotFound));
    }
    Ok(target)
}

pub(super) struct ProviderType;

impl ProviderType {
    const TYPES: &'static [&'static str] = &["email", "sms", "push"];
}

impl Input for ProviderType {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &utopia_validators::object::WhiteList::new(Self::TYPES))
    }
}

impl Parameter for ProviderType {
    fn metadata(&self) -> Value {
        serde_json::json!({"default": "", "validator": "WhiteList", "values": Self::TYPES, "enum": {"name": "MessagingProviderType"}})
    }
}
