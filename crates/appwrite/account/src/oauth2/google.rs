//! Google (`src/Appwrite/Auth/OAuth2/Google.php`).

use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use appwrite_core::Error;

use super::{Exception, Failure, GET, OAuth2, Outcome, POST, Provider, empty, field, is_true, query, text, urlencode};

pub(crate) struct Google {
    base: OAuth2,
    user: Map<String, Json>,
    tokens: Map<String, Json>,
}

impl Google {
    pub(crate) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(
            &[
                "https://www.googleapis.com/auth/userinfo.email",
                "https://www.googleapis.com/auth/userinfo.profile",
                "openid",
            ],
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        );
        Self { base, user: Map::new(), tokens: Map::new() }
    }

    /// `getPrompt()`: the secret's `prompt`, `consent` when it names none.
    fn prompt(&self) -> String {
        let secret = self.base.app_secret_object();
        let prompt = secret.get("prompt");
        if empty(prompt) {
            return "consent".to_owned();
        }
        match prompt {
            Some(Json::Array(items)) => items.iter().map(text).collect::<Vec<_>>().join(" "),
            Some(Json::Object(items)) => items.values().map(text).collect::<Vec<_>>().join(" "),
            _ => String::new(),
        }
    }

    /// `parseTokens($response)`: an answer without an access token is a `424` of the answer.
    fn parse_tokens(response: &str) -> Outcome<Map<String, Json>> {
        match super::assoc(response) {
            Some(tokens) if !empty(tokens.get("access_token")) => Ok(tokens),
            _ => Err(Exception::new(response, 424).into()),
        }
    }

    /// `getUser($accessToken)`: `/oauth2/v3/userinfo`, fetched once, then kept.
    async fn user(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let url = format!("https://www.googleapis.com/oauth2/v3/userinfo?access_token={}", urlencode(access_token));
            let answer = self.base.request(GET, &url, &[], "").await?;
            // `\json_decode($user, true) ?? []`: a scalar would be PHP's `TypeError`.
            self.user = match serde_json::from_str::<Json>(&answer) {
                Err(_) | Ok(Json::Null) => Map::new(),
                Ok(_) => super::assoc(&answer)
                    .ok_or_else(|| Failure::Server(Error::internal("Google did not answer the user as an object.")))?,
            };
        }
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Google {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let scope = self.base.scope();
        let state = self.base.state_json();
        let prompt = self.prompt();
        format!(
            "https://accounts.google.com/o/oauth2/v2/auth?{}",
            query(&[
                ("client_id", Some(&self.base.app_id)),
                ("redirect_uri", Some(&self.base.callback)),
                ("scope", Some(&scope)),
                ("state", Some(&state)),
                ("response_type", Some("code")),
                ("access_type", Some("offline")),
                ("prompt", Some(&prompt)),
            ])
        )
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let secret = self.base.client_secret();
            let url = format!(
                "https://oauth2.googleapis.com/token?{}",
                query(&[
                    ("code", Some(code)),
                    ("client_id", Some(&self.base.app_id)),
                    ("client_secret", Some(&secret)),
                    ("redirect_uri", Some(&self.base.callback)),
                    ("scope", None),
                    ("grant_type", Some("authorization_code")),
                ])
            );
            let answer = self.base.request(POST, &url, &[], "").await?;
            self.tokens = Self::parse_tokens(&answer)?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let secret = self.base.client_secret();
        let url = format!(
            "https://oauth2.googleapis.com/token?{}",
            query(&[
                ("refresh_token", Some(refresh_token)),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&secret)),
                ("grant_type", Some("refresh_token")),
            ])
        );
        let answer = self.base.request(POST, &url, &[], "").await?;
        self.tokens = Self::parse_tokens(&answer)?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "sub"))
    }

    async fn user_email(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "email"))
    }

    async fn is_email_verified(&mut self, access_token: &str) -> Outcome<bool> {
        Ok(is_true(self.user(access_token).await?.get("email_verified")))
    }

    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "name"))
    }

    async fn user_photo(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "picture"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_url_asks_for_consent_unless_the_secret_prompts_otherwise() {
        let google = Google::new("app", "secret", "https://cb", Map::new(), &["openid".into(), "extra".into()]);
        let url = google.login_url("test");
        assert!(
            url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?client_id=app&redirect_uri=https%3A%2F%2Fcb")
        );
        assert!(url.contains(
            "&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fuserinfo.email+https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fuserinfo.profile+openid+extra&"
        ));
        assert!(url.ends_with("&response_type=code&access_type=offline&prompt=consent"), "{url}");
        let google =
            Google::new("app", r#"{"clientSecret":"cs","prompt":["select_account","consent"]}"#, "", Map::new(), &[]);
        assert!(google.login_url("test").ends_with("&prompt=select_account+consent"));
        assert_eq!(google.base.client_secret(), "cs");
    }

    #[test]
    fn tokens_without_an_access_token_are_a_424() {
        assert_eq!(Google::parse_tokens(r#"{"access_token":"a"}"#).unwrap()["access_token"], "a");
        let Err(Failure::Provider(error)) = Google::parse_tokens(r#"{"error":"invalid_grant"}"#) else { panic!() };
        assert_eq!((error.code, error.message.as_str()), (424, "invalid_grant: No description"));
    }
}
