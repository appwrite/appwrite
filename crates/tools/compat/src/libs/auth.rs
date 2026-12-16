//! OpenID Connect prompt helpers, paired with tests/compat/auth/Adapter.php.

use std::hint::black_box;

use serde_json::{Value, json};
use utopia_auth::oauth2::{Prompt, Prompts};

use crate::{
    adapter::{Fault, OpResult, Outcome},
    bench::Bench,
};

pub const OPS: &[&str] = &["prompts.contains", "prompts.parse", "prompt.try_from"];

pub const BENCHES: &[(&str, &str)] = &[("prompts.parse", "Parse and serialize a repeated OIDC prompt list")];

pub fn call(op: &str, args: &Value) -> OpResult {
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
