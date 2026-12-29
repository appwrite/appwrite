//! Account request fields shared by the runtime and SDK declarations.
use appwrite_core::auth::proofs;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::{CustomId, Password, PasswordDictionary, PasswordStrength, Phone, RoleId, uid};
use appwrite_core::{Error, Result};
use serde_json::{Value, json};
use utopia_emails::EmailValidator;
use utopia_validators::object::{AllOf, Assoc, Boolean, Nullable, Range, Text, Validator, WhiteList};

use super::account::mfa::{TOTP, challenges::RECOVERY_CODE};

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
string_input!(NewUserId, RoleId, json!({"validator":"CustomId","default":"","injections":["dbForProject"]}));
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

/// An optional text whose validator accepts an empty string.
pub(crate) struct EmptyText(pub usize);
impl Input for EmptyText {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(self.0, 0))?.unwrap_or_default())
    }
}

impl Parameter for EmptyText {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Text", "max": self.0, "optional": true})
    }
}

/// An optional switch that takes booleans only, off by default.
pub(crate) struct Switch;
impl Input for Switch {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(context.optional(name, json!(false), &Boolean::STRICT)?.as_bool().unwrap_or_default())
    }
}

impl Parameter for Switch {
    fn metadata(&self) -> Value {
        json!({"default": false, "validator": "Boolean", "optional": true})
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

const FACTORS: &[&str] = &["email", "phone", TOTP, RECOVERY_CODE, "custom"];
string_input!(
    Factor,
    WhiteList::new(FACTORS),
    json!({"validator":"WhiteList","strict":false,"values":FACTORS,"default":"","enum":{"name":"AuthenticationFactor"}})
);

const QR_DECISIONS: &[&str] = &["approved", "rejected"];
string_input!(
    QrTokenStatus,
    WhiteList::strict(QR_DECISIONS),
    json!({"validator":"WhiteList","default":"","values":QR_DECISIONS,"enum":{"name":"QRTokenStatus"}})
);

pub(crate) struct UniqueUserId;
impl Input for UniqueUserId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "unique()", &CustomId)?.unwrap_or_default())
    }
}

impl Parameter for UniqueUserId {
    fn metadata(&self) -> Value {
        json!({"validator":"CustomId","default":"unique()","optional":true,"injections":["dbForProject"]})
    }
}

pub(crate) struct RedirectUrl(pub bool);
impl Input for RedirectUrl {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let validator = crate::links::Redirect::of(context);
        if self.0 {
            Ok(context.optional_str(name, "", &validator)?.unwrap_or_default())
        } else {
            context.required_str(name, &validator)
        }
    }
}

impl Parameter for RedirectUrl {
    fn metadata(&self) -> Value {
        json!({"validator":"Redirect","default":"","optional":self.0,"injections":["redirectValidator"]})
    }
}

pub(crate) struct IncludeCurrent;
impl Input for IncludeCurrent {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(php_std::value::truthy(&context.optional(name, json!(true), &Boolean::STRICT)?))
    }
}

impl Parameter for IncludeCurrent {
    fn metadata(&self) -> Value {
        json!({"validator":"Boolean","default":true,"optional":true})
    }
}

pub(crate) struct SessionDuration;
impl Input for SessionDuration {
    type Output = Option<i64>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let duration =
            context.optional(name, Value::Null, &Nullable(Range::new(60, proofs::TOKEN_EXPIRATION_LOGIN_LONG)))?;
        Ok(Range::value(&duration))
    }
}

impl Parameter for SessionDuration {
    fn metadata(&self) -> Value {
        json!({"validator":"Range","nullable":true,"min":60,"max":proofs::TOKEN_EXPIRATION_LOGIN_LONG,"default":null,"optional":true})
    }
}

string_input!(
    IdTokenProvider,
    WhiteList::new(&["apple", "google", "mock", "mock-unverified"]),
    json!({
        "validator": "WhiteList", "default": "",
        "values": ["apple", "google", "mock", "mock-unverified"],
        "enum": {"name": "IdTokenProvider", "exclude": ["mock", "mock-unverified"]},
    })
);

pub(crate) struct AccessTokenExpiry;
impl Input for AccessTokenExpiry {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let expiry = context.optional(name, json!(0), &Range::new(0, 31_536_000))?;
        Ok(Range::value(&expiry).unwrap_or_default())
    }
}

impl Parameter for AccessTokenExpiry {
    fn metadata(&self) -> Value {
        json!({"validator": "Range", "min": 0, "max": 31_536_000, "default": 0, "optional": true})
    }
}

pub(crate) struct JwtDuration;
impl Input for JwtDuration {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let duration = context.optional(name, json!(900), &Range::new(0, 3600))?;
        Ok(Range::value(&duration).unwrap_or(900))
    }
}

impl Parameter for JwtDuration {
    fn metadata(&self) -> Value {
        json!({"validator":"Range","min":0,"max":3600,"default":900,"optional":true})
    }
}

/// The JSON form of a credential the browser returned (`PublicKeyCredential.toJSON()`).
pub(crate) struct Credential;
impl Input for Credential {
    type Output = Value;
    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        context.required(name, &Assoc::default())
    }
}

impl Parameter for Credential {
    fn metadata(&self) -> Value {
        json!({"validator":"Assoc","default":[]})
    }
}

pub(crate) struct PasskeyId;
impl Input for PasskeyId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "unique()", &CustomId)?.unwrap_or_default())
    }
}

impl Parameter for PasskeyId {
    fn metadata(&self) -> Value {
        json!({"validator":"CustomId","default":"unique()","optional":true})
    }
}
