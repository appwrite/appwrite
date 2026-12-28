//! GitLab sign-in, including grants issued before the openid scope was added.
use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query};

pub(super) struct Gitlab {
    base: OAuth2,
    endpoint: String,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

impl Gitlab {
    pub(super) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&["read_user", "openid", "email"], app_id, app_secret, callback, state, scopes);
        let config = base.app_secret_object();
        let endpoint = if empty(config.get("endpoint")) {
            "https://gitlab.com".to_owned()
        } else {
            field(&config, "endpoint").trim_end_matches('/').to_owned()
        };
        Self { base, endpoint, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&self, params: &str) -> Outcome<Map<String, Json>> {
        let url = format!("{}/oauth/token?{params}", self.endpoint);
        let answer = self.base.request(POST, &url, &[], "").await?;
        assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("GitLab did not answer JSON.")))
    }

    async fn user(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let url = format!("{}/oauth/userinfo", self.endpoint);
            let bearer = format!("Bearer {access_token}");
            self.user = match self.base.request(GET, &url, &[("Authorization", &bearer)], "").await {
                Ok(answer) => assoc(&answer).unwrap_or_default(),
                Err(_) => {
                    // The older profile identifies the account but never verifies its email.
                    let params = query(&[("access_token", Some(access_token))]);
                    let url = format!("{}/api/v4/user?{params}", self.endpoint);
                    let answer = self.base.request(GET, &url, &[], "").await?;
                    let profile = assoc(&answer).unwrap_or_default();
                    Map::from_iter(
                        [("sub", "id"), ("email", "email"), ("name", "name"), ("picture", "avatar_url")]
                            .map(|(key, source)| (key.to_owned(), Json::String(field(&profile, source)))),
                    )
                }
            };
        }
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Gitlab {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let params = query(&[
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("scope", Some(&self.base.scope())),
            ("state", Some(&self.base.state_json())),
            ("response_type", Some("code")),
        ]);
        format!("{}/oauth/authorize?{params}", self.endpoint)
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let secret = self.base.app_secret_object();
            let params = query(&[
                ("code", Some(code)),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", secret.get("clientSecret").and_then(Json::as_str)),
                ("redirect_uri", Some(&self.base.callback)),
                ("grant_type", Some("authorization_code")),
            ]);
            self.tokens = self.exchange(&params).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let secret = self.base.app_secret_object();
        let params = query(&[
            ("refresh_token", Some(refresh_token)),
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", secret.get("clientSecret").and_then(Json::as_str)),
            ("grant_type", Some("refresh_token")),
        ]);
        self.tokens = self.exchange(&params).await?;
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
