//! The inputs avatars add to core's.

use std::sync::LazyLock;

use serde_json::{Value, json};
use utopia_validators::Number;
use utopia_validators::object::{ArrayList, Assoc, Boolean, Range, Text, Type, Url, WhiteList};

use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::{KeywordId, timezones, uid_for};
use appwrite_core::{Error, Result};

use crate::photos::Output;
use crate::remote;

fn example(mut metadata: Value, example: Option<&str>) -> Value {
    if let Some(example) = example {
        metadata["example"] = example.into();
    }
    metadata
}

/// A URL Appwrite may fetch on a caller's behalf (`PublicURL`). The host's addresses are checked
/// by the action ([`remote::Remote::check`]), since that asks a DNS server.
pub(crate) struct PublicUrl(pub Option<&'static str>);

impl Parameter for PublicUrl {
    fn metadata(&self) -> Value {
        example(json!({"default":"","validator":"InjectedPublicURL","injections":["publicURL"]}), self.0)
    }
}

impl Input for PublicUrl {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let validator = Url { allowed_schemes: vec!["http".to_owned(), "https".to_owned()], ..Url::default() };
        let url = context.required_str(name, &validator)?;
        remote::is_public(&url).map_err(|reason| Error::invalid_param(name, &reason))?;
        Ok(url)
    }
}

/// An integer from `1` to `2`, `0` by default.
pub(crate) struct Integer(pub i64, pub i64, pub i64, pub &'static str);

impl Parameter for Integer {
    fn metadata(&self) -> Value {
        json!({"default":self.0,"validator":"Range","optional":true,"example":self.3,"min":self.1,"max":self.2})
    }
}

impl Input for Integer {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let value = context.optional(name, self.0.into(), &Range::new(self.1, self.2))?;
        Ok(Range::value(&value).unwrap_or_default())
    }
}

/// A number from `1` to `2`, `0` by default.
pub(crate) struct Decimal(pub i64, pub Number, pub Number, pub &'static str);

impl Parameter for Decimal {
    fn metadata(&self) -> Value {
        let bound = |number: Number| match number {
            Number::Int(number) => json!(number),
            Number::Float(number) => json!(number),
        };
        json!({
            "default":self.0,"validator":"FloatRange","optional":true,"example":self.3,
            "min":bound(self.1),"max":bound(self.2),
        })
    }
}

impl Input for Decimal {
    type Output = f64;

    fn read(&self, context: &mut Context, name: &str) -> Result<f64> {
        let value = context.optional(name, self.0.into(), &Range::with_format(self.1, self.2, Type::Float))?;
        Ok(match php_std::value::numeric(&value) {
            Some(php_std::value::Number::Int(number)) => number as f64,
            Some(php_std::value::Number::Float(number)) => number,
            None => 0.0,
        })
    }
}

/// A switch of the browser, off by default.
pub(crate) struct Switch;

impl Parameter for Switch {
    fn metadata(&self) -> Value {
        json!({"default":false,"validator":"Boolean","optional":true,"example":"true"})
    }
}

impl Input for Switch {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(php_std::value::truthy(&context.optional(name, false.into(), &Boolean::LOOSE)?))
    }
}

/// An optional text of at most `0` characters.
pub(crate) struct Phrase(pub usize, pub &'static str);

impl Parameter for Phrase {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"Text","optional":true,"example":self.1,"max":self.0})
    }
}

impl Input for Phrase {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::new(self.0))?.unwrap_or_default())
    }
}

/// The request headers of a screenshot, by name.
pub(crate) struct Headers;

impl Parameter for Headers {
    fn metadata(&self) -> Value {
        json!({"default":[],"validator":"Assoc","optional":true,"example":"{\"Accept-Language\":\"en-US,en;q=0.9\"}"})
    }
}

impl Input for Headers {
    type Output = Vec<(String, Value)>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(match context.optional(name, json!([]), &Assoc::default())? {
            Value::Object(headers) => headers.into_iter().collect(),
            Value::Array(headers) => headers.into_iter().enumerate().map(|(i, value)| (i.to_string(), value)).collect(),
            _ => Vec::new(),
        })
    }
}

pub(crate) struct Theme;

impl Parameter for Theme {
    fn metadata(&self) -> Value {
        json!({"default":"light","validator":"WhiteList","optional":true,"example":"dark","enum":{"name":"BrowserTheme"},"values":["light","dark"],"strict":false})
    }
}

impl Input for Theme {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "light", &WhiteList::new(&["light", "dark"]))?.unwrap_or_default())
    }
}

pub(crate) struct Timezone;

impl Parameter for Timezone {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"Timezone","optional":true,"example":"America/New_York","enum":{"name":"Timezone"}})
    }
}

impl Input for Timezone {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        static ZONES: LazyLock<WhiteList> = LazyLock::new(|| WhiteList::new(&timezones()));
        Ok(context.optional_str(name, "", &*ZONES)?.unwrap_or_default())
    }
}

/// What the page in a screenshot may use.
pub(crate) struct Permissions;

const PERMISSIONS: &[&str] = &[
    "geolocation",
    "camera",
    "microphone",
    "notifications",
    "midi",
    "push",
    "clipboard-read",
    "clipboard-write",
    "payment-handler",
    "usb",
    "bluetooth",
    "accelerometer",
    "gyroscope",
    "magnetometer",
    "ambient-light-sensor",
    "background-sync",
    "persistent-storage",
    "screen-wake-lock",
    "web-share",
    "xr-spatial-tracking",
];

impl Parameter for Permissions {
    fn metadata(&self) -> Value {
        json!({"default":[],"validator":"WhiteList","optional":true,"example":"[\"geolocation\",\"notifications\"]","enum":{"name":"BrowserPermission"},"arrayMax":0,"strict":false,"values":PERMISSIONS})
    }
}

impl Input for Permissions {
    type Output = Value;

    fn read(&self, context: &mut Context, name: &str) -> Result<Value> {
        context.optional(name, json!([]), &ArrayList::new(WhiteList::new(PERMISSIONS), 0))
    }
}

/// The format of a screenshot.
pub(crate) struct ImageFormat;

/// The formats `auto` picks from the `Accept` header, in order (`storage-outputs-auto`).
pub(crate) const NEGOTIATED: &[(&str, &str)] = &[("avif", "image/avif"), ("webp", "image/webp")];

pub(crate) struct Format {
    /// Empty to keep the screenshot's own.
    pub name: String,
    /// `auto`: the `Accept` header picked it.
    pub negotiated: bool,
}

impl Parameter for ImageFormat {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"ImageFormat","optional":true,"example":"jpeg","enum":{"name":"ImageFormat"}})
    }
}

impl Input for ImageFormat {
    type Output = Format;

    fn read(&self, context: &mut Context, name: &str) -> Result<Format> {
        let formats = WhiteList::strict(&["jpg", "jpeg", "png", "webp", "heic", "avif", "gif", "auto"]);
        let format = context.optional_str(name, "", &formats)?.unwrap_or_default();
        if format != "auto" {
            return Ok(Format { name: format, negotiated: false });
        }
        // As the cache key resolves it, so cached and fresh responses match.
        let resolved = context.negotiated_params().into_iter().find(|(param, _)| param == name);
        Ok(Format { name: resolved.map(|(_, format)| format).unwrap_or_default(), negotiated: true })
    }
}

/// The format of a user or team photo.
pub(crate) struct PhotoFormat;

impl Parameter for PhotoFormat {
    fn metadata(&self) -> Value {
        json!({"default":"png","validator":"WhiteList","optional":true,"values":["png","jpg","webp"],"strict":true})
    }
}

impl Input for PhotoFormat {
    type Output = Output;

    fn read(&self, context: &mut Context, name: &str) -> Result<Output> {
        let formats = WhiteList::strict(&["png", "jpg", "webp"]);
        Ok(match context.optional_str(name, "png", &formats)?.as_deref() {
            Some("jpg") => Output::Jpg,
            Some("webp") => Output::Webp,
            _ => Output::Png,
        })
    }
}

/// The least suitable photo Gravatar and Libravatar may answer with.
pub(crate) struct Rating;

impl Parameter for Rating {
    fn metadata(&self) -> Value {
        json!({"default":"g","validator":"WhiteList","optional":true,"values":["g","pg","r","x"],"strict":true})
    }
}

impl Input for Rating {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let ratings = WhiteList::strict(&["g", "pg", "r", "x"]);
        Ok(context.optional_str(name, "g", &ratings)?.unwrap_or_default())
    }
}

/// A user's ID, or [`CURRENT`] for the caller.
pub(crate) struct PhotoUserId;

pub(crate) const CURRENT: &str = "current()";

impl Parameter for PhotoUserId {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"PhotoUserId","optional":true,"injections":["dbForProject"],"example":CURRENT})
    }
}

impl Input for PhotoUserId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let validator = KeywordId(CURRENT, context.db()?.max_uid_length());
        Ok(context.optional_str(name, "", &validator)?.unwrap_or_default())
    }
}

/// The SHA-256 of an email address, in lower case.
pub(crate) struct EmailHash;

impl Parameter for EmailHash {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"Text","optional":true,"max":64,"min":64,"alphabet":"hex"})
    }
}

impl Input for EmailHash {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let digits = ('0'..='9').chain('a'..='f').chain('A'..='F').map(String::from);
        let validator = Text::with_min(64, 64).with_allow_list(digits);
        Ok(context.optional_str(name, "", &validator)?.unwrap_or_default().to_ascii_lowercase())
    }
}

/// A name, which may be empty.
pub(crate) struct Name;

impl Parameter for Name {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"Text","optional":true,"max":128,"min":0})
    }
}

impl Input for Name {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(128, 0))?.unwrap_or_default())
    }
}

/// The user whose photo changes, the caller when empty.
pub(crate) struct UserId;

impl Parameter for UserId {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"UID","optional":true,"injections":["dbForProject"]})
    }
}

impl Input for UserId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let validator = uid_for(&context.db()?);
        Ok(context.optional_str(name, "", &validator)?.unwrap_or_default())
    }
}

/// The photo of an upload, which [`Upload::read`] checks.
pub(crate) struct Photo;

pub(crate) struct Upload {
    pub file: Option<Value>,
    /// The request carries one chunk of the file.
    pub chunked: bool,
}

impl Parameter for Photo {
    fn metadata(&self) -> Value {
        json!({"default":[],"validator":"File","skipValidation":true})
    }
}

impl Input for Photo {
    type Output = Upload;

    fn read(&self, context: &mut Context, name: &str) -> Result<Upload> {
        let sent = |name: &str| context.request.files(name).filter(|file| !php_std::value::empty(file)).cloned();
        let range = context.request.header_or_empty("content-range");
        Ok(Upload {
            // The GraphQL multipart specification names files by their index.
            file: sent(name).or_else(|| sent("0")),
            chunked: !range.is_empty() && range != "0",
        })
    }
}
