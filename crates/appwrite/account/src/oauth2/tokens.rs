//! GitHub, Hugging Face and Cloudflare accept either JSON or a form-encoded token response.
use super::{Exception, Outcome, empty};
use serde_json::{Map, Value as Json};

/// `parseTokens($response)`: JSON, else a query string; an `error` in it, or no access
/// token, is a `400`.
pub(super) fn parse_tokens(response: &str, provider: &str) -> Outcome<Map<String, Json>> {
    let tokens = match super::assoc(response) {
        Some(tokens) => tokens,
        None => match php_std::types::Value::Array(php_std::encoding::parse_str(response.as_bytes())).to_json() {
            Json::Object(map) => map,
            Json::Array(items) => items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
            _ => Map::new(),
        },
    };
    if tokens.get("error").is_some_and(|error| !error.is_null()) {
        let encoded = php_std::json::to_string(&Json::Object(tokens.clone()), php_std::json::Flags::NONE)
            .unwrap_or_else(|_| "{}".to_owned());
        return Err(Exception::new(&encoded, 400).into());
    }
    if empty(tokens.get("access_token")) {
        let encoded = php_std::json::to_string(
            &serde_json::json!({
                "error": "access_token_missing",
                "error_description": format!("{provider} did not return an access token."),
            }),
            php_std::json::Flags::NONE,
        )
        .unwrap_or_default();
        return Err(Exception::new(&encoded, 400).into());
    }
    Ok(tokens)
}
