//! GitHub (`src/Appwrite/Auth/OAuth2/Github.php`): the sign-in half of it. The repository and
//! credential checks VCS uses stay on PHP.

use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Exception, GET, OAuth2, Outcome, POST, Provider, empty, field, is_true, query, text, urlencode};

pub(crate) struct Github {
    base: OAuth2,
    user: Map<String, Json>,
    tokens: Map<String, Json>,
}

impl Github {
    pub(crate) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&["user:email"], app_id, app_secret, callback, state, scopes);
        Self { base, user: Map::new(), tokens: Map::new() }
    }

    /// `getPrompt()`: `\implode(' ', $secret['prompt'] ?? [])`.
    fn prompt(&self) -> String {
        implode(self.base.app_secret_object().get("prompt"))
    }

    /// `parseTokens($response)`: JSON, else a query string; an `error` in it, or no access
    /// token, is a `400`.
    fn parse_tokens(response: &str) -> Outcome<Map<String, Json>> {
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
                    "error_description": "GitHub did not return an access token.",
                }),
                php_std::json::Flags::NONE,
            )
            .unwrap_or_default();
            return Err(Exception::new(&encoded, 400).into());
        }
        Ok(tokens)
    }

    /// `getUser($accessToken)`: the user, with its primary verified address (else its last
    /// verified one) from `/user/emails`. Fetched once, then kept.
    async fn user(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let authorization = format!("token {}", urlencode(access_token));
            let headers = [("Authorization", authorization.as_str())];
            let answer = self.base.request(GET, "https://api.github.com/user", &headers, "").await?;
            let Some(user) = super::assoc(&answer) else {
                return Err(Exception::new("GitHub did not return valid user information.", 400).into());
            };
            self.user = user;
            let emails = self.base.request(GET, "https://api.github.com/user/emails", &headers, "").await?;
            let emails: Vec<Json> = match serde_json::from_str::<Json>(&emails) {
                Ok(Json::Array(items)) => items,
                Ok(Json::Object(map)) => map.into_iter().map(|(_, v)| v).collect(),
                _ => Vec::new(),
            };
            let mut verified_email: Option<&Map<String, Json>> = None;
            let mut primary_email: Option<&Map<String, Json>> = None;
            for email in &emails {
                let Json::Object(email) = email else { continue };
                if email.get("verified") == Some(&Json::Bool(true)) {
                    verified_email = Some(email);
                    if email.get("primary") == Some(&Json::Bool(true)) {
                        primary_email = Some(email);
                    }
                }
            }
            let chosen = primary_email.filter(|e| !e.is_empty()).or(verified_email.filter(|e| !e.is_empty()));
            if let Some(email) = chosen {
                self.user.insert("email".into(), email.get("email").cloned().unwrap_or(Json::Null));
                self.user.insert("verified".into(), email.get("verified").cloned().unwrap_or(Json::Null));
            }
        }
        Ok(&self.user)
    }
}

/// `\implode(' ', $value ?? [])` of a list of scalars.
fn implode(value: Option<&Json>) -> String {
    match value {
        Some(Json::Array(items)) => items.iter().map(text).collect::<Vec<_>>().join(" "),
        Some(Json::Object(items)) => items.values().map(text).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

#[async_trait]
impl Provider for Github {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let scope = self.base.scope();
        let state = self.base.state_json();
        let prompt = self.prompt();
        format!(
            "https://github.com/login/oauth/authorize?{}",
            query(&[
                ("client_id", Some(&self.base.app_id)),
                ("redirect_uri", Some(&self.base.callback)),
                ("scope", Some(&scope)),
                ("state", Some(&state)),
                ("prompt", Some(prompt.as_str()).filter(|p| !p.is_empty() && *p != "0")),
            ])
        )
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let secret = self.base.client_secret();
            let payload = query(&[
                ("client_id", Some(&self.base.app_id)),
                ("redirect_uri", Some(&self.base.callback)),
                ("client_secret", Some(&secret)),
                ("code", Some(code)),
            ]);
            let answer = self
                .base
                .request(
                    POST,
                    "https://github.com/login/oauth/access_token",
                    &[("Accept", "application/json")],
                    &payload,
                )
                .await?;
            self.tokens = Self::parse_tokens(&answer)?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let secret = self.base.client_secret();
        let payload = query(&[
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&secret)),
            ("grant_type", Some("refresh_token")),
            ("refresh_token", Some(refresh_token)),
        ]);
        let answer = self
            .base
            .request(POST, "https://github.com/login/oauth/access_token", &[("Accept", "application/json")], &payload)
            .await?;
        self.tokens = Self::parse_tokens(&answer)?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "id"))
    }

    async fn user_email(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "email"))
    }

    async fn is_email_verified(&mut self, access_token: &str) -> Outcome<bool> {
        Ok(is_true(self.user(access_token).await?.get("verified")))
    }

    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "name"))
    }

    async fn user_photo(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "avatar_url"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_url_prompts_only_when_the_secret_asks() {
        let github = Github::new("app", "secret", "https://cb", Map::new(), &[]);
        let url = github.login_url("test");
        assert!(
            url.starts_with(
                "https://github.com/login/oauth/authorize?client_id=app&redirect_uri=https%3A%2F%2Fcb&scope=user%3Aemail&state="
            ),
            "{url}"
        );
        assert!(!url.contains("prompt"));
        let github =
            Github::new("app", r#"{"clientSecret":"s","prompt":["select_account"]}"#, "https://cb", Map::new(), &[]);
        assert!(github.login_url("test").ends_with("&prompt=select_account"));
        assert_eq!(github.base.client_secret(), "s");
    }

    #[test]
    fn tokens_are_json_or_a_query_string() {
        let tokens = Github::parse_tokens("access_token=abc&scope=user").unwrap();
        assert_eq!(tokens["access_token"], "abc");
        let tokens = Github::parse_tokens(r#"{"access_token":"j"}"#).unwrap();
        assert_eq!(tokens["access_token"], "j");
        let Err(super::super::Failure::Provider(error)) =
            Github::parse_tokens("error=bad_verification_code&error_description=The+code")
        else {
            panic!("an error")
        };
        assert_eq!((error.code, error.message.as_str()), (400, "bad_verification_code: The code"));
        let Err(super::super::Failure::Provider(missing)) = Github::parse_tokens("{}") else { panic!("missing") };
        assert_eq!(missing.message, "access_token_missing: GitHub did not return an access token.");
    }
}
