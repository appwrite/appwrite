//! Parameters the issue and release routes share. A `New*` parameter left out, or sent as `null`,
//! keeps what is stored.

use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::upload::File;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value as Json, json};
use utopia_database::validator::datetime::Datetime;
use utopia_validators::object::{Range, Text, Validator, WhiteList};

fn text(context: &Context, name: &str, validator: &dyn Validator) -> Result<Option<String>> {
    Ok(context.optional(name, Json::Null, validator)?.as_str().map(str::to_owned))
}

/// Text up to `.0` characters; empty clears it.
pub struct NewText(pub usize);
impl Parameter for NewText {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"Text","max":self.0,"min":0,"optional":true,"nullable":true})
    }
}
impl Input for NewText {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        text(context, name, &Text::with_min(self.0, 0))
    }
}

/// One of `values`, an SDK enum named `enum`.
pub struct NewChoice(pub &'static [&'static str], pub &'static str);
impl Parameter for NewChoice {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"WhiteList","strict":true,"values":self.0,"optional":true,"nullable":true,"enum":{"name":self.1}})
    }
}
impl Input for NewChoice {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        text(context, name, &WhiteList::strict(self.0))
    }
}

/// One of `values`, the first by default, an SDK enum named `enum`.
pub struct Choice(pub &'static [&'static str], pub &'static str);
impl Parameter for Choice {
    fn metadata(&self) -> Json {
        json!({"default":self.0[0],"validator":"WhiteList","strict":true,"values":self.0,"optional":true,"enum":{"name":self.1}})
    }
}
impl Input for Choice {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, self.0[0], &WhiteList::strict(self.0))?.unwrap_or_else(|| self.0[0].to_owned()))
    }
}

pub struct NewDate;
impl Parameter for NewDate {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"Datetime","optional":true,"nullable":true})
    }
}
impl Input for NewDate {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        text(context, name, &Datetime::default())
    }
}

/// A date, empty when it is left out.
pub struct Date;
impl Parameter for Date {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"Datetime","optional":true})
    }
}
impl Input for Date {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Datetime::default())?.unwrap_or_default())
    }
}

/// A whole number from 1 up to `.0`.
pub struct NewCount(pub i64);
impl Parameter for NewCount {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"Range","min":1,"max":self.0,"optional":true,"nullable":true})
    }
}
impl Input for NewCount {
    type Output = Option<i64>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(Range::value(&context.optional(name, Json::Null, &Range::new(1, self.0))?))
    }
}

/// A file sent whole in one multipart request.
pub struct Upload;
impl Parameter for Upload {
    fn metadata(&self) -> Json {
        json!({"default":[],"validator":"File","skipValidation":true})
    }
}
impl Input for Upload {
    type Output = File;
    fn read(&self, context: &mut Context, name: &str) -> Result<File> {
        let range = context.request.header_or_empty("content-range");
        if !range.is_empty() && range != "0" {
            let message = "An artifact must be sent in a single request";
            return Err(Error::with_message(ErrorType::StorageInvalidContentRange, message));
        }
        let file = context.request.files(name).filter(|file| file.is_object() || file.is_array());
        File::try_from(file.ok_or_else(|| Error::new(ErrorType::StorageFileEmpty))?)
    }
}
