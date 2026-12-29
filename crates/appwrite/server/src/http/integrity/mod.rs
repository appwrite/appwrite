//! PHP-served Integrity SDK declarations in registration order.
use appwrite_core::platform::params::{Bool, Parameter, PlatformCustomId, PlatformUid, StaticQueries, Uid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

struct Text(usize);
impl Parameter for Text {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","default":"","max":self.0,"requireNonBlank":true})
    }
}

struct Expiry;
impl Parameter for Expiry {
    fn metadata(&self) -> Value {
        json!({"validator":"Datetime","future":true,"default":""})
    }
}

const LABELS: Labels =
    Labels { abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 60, 60)], integrity: false, ..Labels::NONE };
const GROUPS: &[Group] = &[Group::Api, Group::Integrity];
const AUTH: &[&str] = &["Session"];
const SERVER_AUTH: &[&str] = &["Admin", "Key"];

pub mod tokens;

pub(crate) const ROUTES: &[Route] = &[
    tokens::android::create::ROUTE,
    tokens::android::update::ROUTE,
    tokens::debug::create::ROUTE,
    tokens::debug::list::ROUTE,
    tokens::debug::delete::ROUTE,
];
