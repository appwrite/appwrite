//! Account request fields shared by the runtime and SDK declarations.
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::{CustomId, Password, PasswordDictionary, PasswordStrength, Phone, uid};
use appwrite_core::{Error, Result};
use serde_json::{Value, json};
use utopia_emails::EmailValidator;
use utopia_validators::object::{AllOf, Assoc, Boolean, Text, Validator, WhiteList};

use super::account::mfa::TOTP;

macro_rules! string_input {
    ($field:ident, $validator:expr, $metadata:expr) => {
        pub(crate) struct $field;
        impl Input for $field {
            type Output = String;
            fn read(&self, context: &mut Context, name: &str) -> Result<String> {
                context.required_str(name, &$validator)
            }
        }
        impl Parameter for $field {
            fn metadata(&self) -> Value {
                $metadata
            }
        }
    };
}

string_input!(Custom, CustomId, json!({"validator":"CustomId","default":"","injections":["dbForProject"]}));
string_input!(PasswordInput, Password::default(), json!({"validator":"Password","default":""}));
string_input!(PhoneInput, Phone::default(), json!({"validator":"Phone","default":""}));
string_input!(EmailInput, EmailValidator::default(), json!({"validator":"Email","default":""}));
string_input!(
    AuthenticatorType,
    WhiteList::new(&[TOTP]),
    json!({
        "validator":"WhiteList", "strict":false, "default":null, "values":[TOTP], "enum":{"name":"AuthenticatorType"},
    })
);

pub(crate) struct MfaEnabled;
impl Input for MfaEnabled {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(php_std::value::truthy(&context.required(name, &Boolean::STRICT)?))
    }
}
impl Parameter for MfaEnabled {
    fn metadata(&self) -> Value {
        json!({"validator":"Boolean","default":null})
    }
}

pub(crate) struct Preferences;
impl Input for Preferences {
    type Output = Value;
    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        // PHP decodes only the outer empty object as an empty array.
        let prefs = match context.param(name).ok_or_else(|| Error::missing_param(name))? {
            Value::Object(fields) if fields.is_empty() => Value::Array(Vec::new()),
            other => other.clone(),
        };
        Assoc::default().check(&prefs).map_err(|description| Error::invalid_param(name, &description))?;
        Ok(prefs)
    }
}
impl Parameter for Preferences {
    fn metadata(&self) -> Value {
        json!({"validator":"Assoc","default":[], "example":r#"{"language":"en","timezone":"UTC","darkTheme":true}"#})
    }
}

pub(crate) struct NewPassword;
impl Input for NewPassword {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let state = context.state.clone();
        let validator = AllOf::new(vec![
            Box::new(PasswordStrength::from_policy(context.project.auth("passwordStrength"), false))
                as Box<dyn Validator + '_>,
            Box::new(PasswordDictionary {
                dictionary: &state.dictionary,
                enabled: context.project.auth_bool("passwordDictionary", false),
                allow_empty: false,
                deny_list: context.project.auth_strings("passwordDictionaryDenyList"),
            }),
        ]);
        context.required_str(name, &validator)
    }
}
impl Parameter for NewPassword {
    fn metadata(&self) -> Value {
        json!({"validator":"PasswordFormat","default":"","injections":["project","passwordsDictionary"]})
    }
}

pub(crate) struct OldPassword;
impl Input for OldPassword {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(256, 0))?.unwrap_or_default())
    }
}
impl Parameter for OldPassword {
    fn metadata(&self) -> Value {
        json!({"validator":"PasswordFormat","default":"","max":256,"optional":true})
    }
}

pub(crate) struct OptionalUid;
impl Input for OptionalUid {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &uid())?.unwrap_or_default())
    }
}
impl Parameter for OptionalUid {
    fn metadata(&self) -> Value {
        json!({"validator":"UID","default":"","injections":["dbForProject"],"optional":true})
    }
}

pub(crate) struct Environment;
const ENVIRONMENTS: &[&str] = &["sandbox", "production"];
impl Input for Environment {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &WhiteList::strict(ENVIRONMENTS))?.unwrap_or_default())
    }
}
impl Parameter for Environment {
    fn metadata(&self) -> Value {
        json!({"validator":"WhiteList","values":ENVIRONMENTS,"default":"","optional":true})
    }
}
