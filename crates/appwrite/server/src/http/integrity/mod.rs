//! PHP-served Integrity SDK declarations in registration order.
use appwrite_core::platform::params::{Parameter, Uid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

struct Text(usize);
impl Parameter for Text {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","default":"","max":self.0,"requireNonBlank":true})
    }
}

struct Action;
impl Parameter for Action {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","default":"integrity","optional":true,"max":128,"requireNonBlank":true})
    }
}

const LABELS: Labels =
    Labels { abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 60, 60)], integrity: false, ..Labels::NONE };
const GROUPS: &[Group] = &[Group::Api, Group::Integrity];
const AUTH: &[&str] = &["Session"];

pub mod tokens;

pub(crate) const ROUTES: &[Route] = &[
    tokens::proof_of_work::create::ROUTE,
    tokens::proof_of_work::update::ROUTE,
    tokens::turnstile::create::ROUTE,
    tokens::recaptcha::create::ROUTE,
    tokens::play_integrity::create::ROUTE,
    tokens::play_integrity::update::ROUTE,
    tokens::debug::create::ROUTE,
];
