//! Auth enums and OpenID Connect prompt helpers, paired with tests/compat/auth/Adapter.php.

use std::hint::black_box;

use serde_json::{Value, json};
use utopia_auth::Error;
use utopia_auth::jwt::{Claim, Header};
use utopia_auth::oauth2::{AuthorizationDetail, Par, Prompt, Prompts};

use crate::{
    adapter::{Fault, OpResult, Outcome, bytes, bytes_value},
    bench::Bench,
};

pub const OPS: &[&str] = &[
    "enums.values",
    "oauth2.errors",
    "par.from_id",
    "par.from_request_uri",
    "prompts.contains",
    "prompts.parse",
    "prompt.try_from",
];

pub const BENCHES: &[(&str, &str)] = &[
    ("enums.lookup", "Look up a claim, a header and an authorization detail"),
    ("par.parse", "Parse and serialize a pushed authorization request URI"),
    ("prompts.parse", "Parse and serialize a repeated OIDC prompt list"),
];

pub fn call(op: &str, args: &Value) -> OpResult {
    if op == "enums.values" {
        return Ok(Outcome::ok(json!({
            "AuthorizationDetail": AuthorizationDetail::ALL.map(AuthorizationDetail::as_str),
            "Claim": Claim::ALL.map(Claim::as_str),
            "Header": Header::ALL.map(Header::as_str),
        })));
    }
    if op == "oauth2.errors" {
        let errors = [
            Error::InvalidClientMetadata(String::new()),
            Error::InvalidPrompt(Vec::new()),
            Error::InvalidRequestUri(String::new()),
            Error::InvalidResource(String::new()),
        ];
        return Ok(Outcome::ok(json!(errors.map(|error| (error.php_class(), error.oauth2_code())))));
    }
    if matches!(op, "par.from_id" | "par.from_request_uri") {
        let field = |key: &str| {
            args.get(key).and_then(bytes).ok_or_else(|| Fault::new(format!("auth: expected string for {key}")))
        };
        let prefix = field("prefix")?;
        let result = if op == "par.from_id" {
            Par::from_id(&prefix, &field("id")?)
        } else {
            Par::from_request_uri(&prefix, &field("requestUri")?)
        };
        return Ok(match result {
            Ok(par) => Outcome::ok(json!([bytes_value(par.id()), bytes_value(&par.request_uri())])),
            Err(error) => Outcome::err_bytes(error.php_class(), error.message_bytes()),
        });
    }
    let prompt =
        args.get("prompt").and_then(Value::as_str).ok_or_else(|| Fault::new("auth: prompt must be a string"))?;
    match op {
        "prompt.try_from" => Ok(Outcome::ok(Prompt::from_name(prompt.as_bytes()).map(Prompt::as_str))),
        "prompts.parse" => {
            let prompts = match Prompts::from_string(prompt.as_bytes()) {
                Ok(prompts) => prompts,
                Err(error) => return Ok(Outcome::err_bytes(error.php_class(), error.message_bytes())),
            };
            Ok(Outcome::ok(json!({"array": prompts.to_vec(), "string": prompts.to_string_value()})))
        }
        "prompts.contains" => {
            let requested = args
                .get("requested")
                .and_then(Value::as_str)
                .ok_or_else(|| Fault::new("auth: requested must be a string"))?;
            let prompts = match Prompts::from_string(prompt.as_bytes()) {
                Ok(prompts) => prompts,
                Err(error) => return Ok(Outcome::err_bytes(error.php_class(), error.message_bytes())),
            };
            let Some(prompt) = Prompt::from_name(requested.as_bytes()) else {
                return Ok(Outcome::err(
                    "ValueError",
                    format!("\"{requested}\" is not a valid backing value for enum Utopia\\Auth\\Enums\\Prompt"),
                ));
            };
            Ok(Outcome::ok(prompts.contains(prompt)))
        }
        _ => Err(Fault::new(format!("auth: unknown operation `{op}`"))),
    }
}

pub fn bench(name: &str) -> Result<Bench, Fault> {
    match name {
        "enums.lookup" => {
            let lookup = || {
                (
                    Claim::from_name(black_box("client_id")),
                    Header::from_name(black_box("kid")),
                    AuthorizationDetail::from_name(black_box("actions")),
                )
            };
            assert_eq!(lookup(), (Some(Claim::ClientId), Some(Header::KeyId), Some(AuthorizationDetail::Actions)));
            Ok(Bench::sync(move || {
                black_box(lookup());
            }))
        }
        "par.parse" => {
            let prefix = b"urn:appwrite:oauth2:request:";
            let uri = b"urn:appwrite:oauth2:request:grant123";
            let parsed = Par::from_request_uri(prefix, uri).expect("valid PAR fixture");
            assert_eq!(parsed.id(), b"grant123");
            assert_eq!(parsed.request_uri(), uri);
            Ok(Bench::sync(move || {
                let parsed = Par::from_request_uri(black_box(prefix), black_box(uri)).expect("valid PAR fixture");
                black_box((parsed.id(), parsed.request_uri()));
            }))
        }
        "prompts.parse" => {
            let input = "login consent select_account consent";
            let parsed = Prompts::from_string(input.as_bytes()).expect("valid prompt fixture");
            assert_eq!(parsed.to_vec(), ["login", "consent", "select_account"]);
            Ok(Bench::sync(move || {
                let parsed = Prompts::from_string(input.as_bytes()).expect("valid prompt fixture");
                black_box((parsed.to_vec(), parsed.to_string_value()));
            }))
        }
        _ => Err(Fault::new(format!("auth: unknown benchmark {name}"))),
    }
}
