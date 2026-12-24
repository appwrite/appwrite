//! The inputs avatars add to core's.

use std::sync::LazyLock;

use serde_json::{Value, json};
use utopia_image::OutputFormat;
use utopia_validators::Number;
use utopia_validators::object::{ArrayList, Assoc, Range, Text, Type, WhiteList};

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::{self, KeywordId, timezones, uid_for};

use crate::photos::Upload;

/// A URL Appwrite may fetch on a caller's behalf. The host's addresses are checked by the action
/// ([`Remote::check`](crate::remote::Remote::check)), since that asks a DNS server.
pub(crate) struct PublicUrl;

impl Parameter for PublicUrl {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"InjectedPublicURL","injections":["publicURL"]})
    }
}

impl Input for PublicUrl {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &validators::PublicUrl)
    }
}

/// A number from `1` to `2`, `0` by default.
pub(crate) struct Decimal(pub i64, pub Number, pub Number);

impl Parameter for Decimal {
    fn metadata(&self) -> Value {
        let bound = |number: Number| match number {
            Number::Int(number) => json!(number),
            Number::Float(number) => json!(number),
        };
        json!({
            "default":self.0,"validator":"FloatRange","optional":true,"min":bound(self.1),"max":bound(self.2),
        })
    }
}

impl Input for Decimal {
    type Output = f64;

    fn read(&self, context: &mut Context, name: &str) -> Result<f64> {
        let value = context.optional(name, self.0.into(), &Range::with_format(self.1, self.2, Type::Float))?;
        Ok(php_std::value::numeric(&value).map_or(0.0, Number::as_f64))
    }
}

/// The request headers of a screenshot, by name.
pub(crate) struct Headers;

impl Parameter for Headers {
    fn metadata(&self) -> Value {
        json!({"default":[],"validator":"Assoc","optional":true})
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
        json!({"default":"light","validator":"WhiteList","optional":true,"enum":{"name":"BrowserTheme"},"values":["light","dark"],"strict":false})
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
        json!({"default":"","validator":"Timezone","optional":true,"enum":{"name":"Timezone"}})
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
        json!({"default":[],"validator":"WhiteList","optional":true,"enum":{"name":"BrowserPermission"},"arrayMax":0,"strict":false,"values":PERMISSIONS})
    }
}

impl Input for Permissions {
    type Output = Vec<Value>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Vec<Value>> {
        let permissions = context.optional(name, json!([]), &ArrayList::new(WhiteList::new(PERMISSIONS), 0))?;
        Ok(match permissions {
            Value::Array(permissions) => permissions,
            _ => Vec::new(),
        })
    }
}

/// The format of a screenshot.
pub(crate) struct ImageFormat;

pub(crate) struct Format {
    /// `None` to keep the screenshot's own.
    pub output: Option<OutputFormat>,
    /// `auto`: the `Accept` header picked it.
    pub negotiated: bool,
}

impl Parameter for ImageFormat {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"ImageFormat","optional":true,"enum":{"name":"ImageFormat"}})
    }
}

impl Input for ImageFormat {
    type Output = Format;

    fn read(&self, context: &mut Context, name: &str) -> Result<Format> {
        let formats = WhiteList::strict(&["jpg", "jpeg", "png", "webp", "heic", "avif", "gif", "auto"]);
        let format = context.optional_str(name, "", &formats)?.unwrap_or_default();
        if format != "auto" {
            return Ok(Format { output: format.parse().ok(), negotiated: false });
        }
        // As the cache key resolves it, so cached and fresh responses match.
        let resolved = context.negotiated_params().into_iter().find(|(param, _)| param == name);
        Ok(Format { output: resolved.and_then(|(_, format)| format.parse().ok()), negotiated: true })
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
    type Output = OutputFormat;

    fn read(&self, context: &mut Context, name: &str) -> Result<OutputFormat> {
        let formats = WhiteList::strict(&["png", "jpg", "webp"]);
        let format = context.optional_str(name, "png", &formats)?;
        Ok(format.and_then(|format| format.parse().ok()).unwrap_or(OutputFormat::Png))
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
        json!({"default":"","validator":"PhotoUserId","optional":true,"injections":["dbForProject"]})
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
