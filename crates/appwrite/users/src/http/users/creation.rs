//! Input rules shared by user creation and the hash import routes.

use serde_json::{Value, json};
use utopia_emails::EmailValidator;
use utopia_validators::object::{AllOf, Nullable, Range, Validator, WhiteList};

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::{Password, PasswordDictionary, PasswordStrength, Phone, hash};

pub(super) struct Email;
impl Parameter for Email {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Email"})
    }
}
impl Input for Email {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &EmailValidator::default())
    }
}

pub(super) struct Contact(pub ContactKind);
pub(super) enum ContactKind {
    Email,
    Phone,
}
impl Parameter for Contact {
    fn metadata(&self) -> Value {
        let validator = match self.0 {
            ContactKind::Email => "Email",
            ContactKind::Phone => "Phone",
        };
        json!({"default": null, "validator": validator, "nullable": true, "optional": true})
    }
}
impl Input for Contact {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = match self.0 {
            ContactKind::Email => context.optional(name, Value::Null, &Nullable(EmailValidator::default()))?,
            ContactKind::Phone => context.optional(name, Value::Null, &Nullable(Phone::default()))?,
        };
        Ok(value.as_str().map(str::to_owned))
    }
}

pub(super) struct NewPassword;
impl Parameter for NewPassword {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "Password", "optional": true, "nullable": true})
    }
}
impl Input for NewPassword {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let validator = Nullable(AllOf::new(vec![
            Box::new(PasswordStrength::from_policy(context.project.auth("passwordStrength"), false))
                as Box<dyn Validator + '_>,
            Box::new(PasswordDictionary {
                dictionary: &context.state.dictionary,
                enabled: context.project.auth_bool("passwordDictionary", false),
                allow_empty: false,
                deny_list: context.project.auth_strings("passwordDictionaryDenyList"),
            }),
        ]));
        let value = context.optional(name, Value::String(String::new()), &validator)?;
        Ok(value.as_str().map(str::to_owned))
    }
}

pub(super) struct ImportedPassword(pub HashKind);
pub(super) enum HashKind {
    Argon2,
    Bcrypt,
    Phpass,
    Other,
}
impl Parameter for ImportedPassword {
    fn metadata(&self) -> Value {
        let validator = match self.0 {
            HashKind::Argon2 => "Argon2",
            HashKind::Bcrypt => "Bcrypt",
            HashKind::Phpass => "PHPass",
            HashKind::Other => "Password",
        };
        json!({"default": "", "validator": validator})
    }
}
impl Input for ImportedPassword {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        match self.0 {
            HashKind::Argon2 => context.required_str(name, &hash::Argon2),
            HashKind::Bcrypt => context.required_str(name, &hash::Bcrypt),
            HashKind::Phpass => context.required_str(name, &hash::PHPass),
            HashKind::Other => context.required_str(name, &Password::default()),
        }
    }
}

pub(super) struct ScryptCost(pub i64, pub i64, pub i64);
impl Parameter for ScryptCost {
    fn metadata(&self) -> Value {
        json!({"default": self.2, "validator": "Range", "min": self.0, "max": self.1, "example": self.2.to_string()})
    }
}
impl Input for ScryptCost {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let value = context.required(name, &Range::new(self.0, self.1))?;
        Ok(Range::value(&value).unwrap_or(0))
    }
}

pub(super) struct ShaVersion;
impl ShaVersion {
    const VERSIONS: &'static [&'static str] = &[
        "sha1",
        "sha224",
        "sha256",
        "sha384",
        "sha512/224",
        "sha512/256",
        "sha512",
        "sha3-224",
        "sha3-256",
        "sha3-384",
        "sha3-512",
    ];
}
impl Parameter for ShaVersion {
    fn metadata(&self) -> Value {
        json!({"default": "", "validator": "WhiteList", "values": Self::VERSIONS, "optional": true, "enum": {"name": "PasswordHash"}})
    }
}
impl Input for ShaVersion {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.optional_str(name, "", &WhiteList::new(Self::VERSIONS))
    }
}
