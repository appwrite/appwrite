use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, query, text, urlencode};

pub(crate) struct Reddit {
    base: OAuth2,
    agent: String,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

impl Reddit {
    pub(crate) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        Self {
            base: OAuth2::new(&["identity"], app_id, app_secret, callback, state, scopes),
            agent: format!("web:{app_id}:1.0 (by Appwrite)"),
            tokens: Map::new(),
            user: Map::new(),
        }
    }

    async fn exchange(&mut self, body: &str) -> Outcome<()> {
        let credentials = format!("{}:{}", self.base.app_id, self.base.app_secret);
        let auth = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let response = self
            .base
            .request(
                POST,
                "https://www.reddit.com/api/v1/access_token",
                &[("Authorization", &auth), ("User-Agent", &self.agent)],
                body,
            )
            .await?;
        self.tokens =
            assoc(&response).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn attribute(&mut self, token: &str, key: &str) -> Outcome<String> {
        if self.user.is_empty() {
            let bearer = format!("Bearer {}", urlencode(token));
            let response = self
                .base
                .request(
                    GET,
                    "https://oauth.reddit.com/api/v1/me",
                    &[("Authorization", &bearer), ("User-Agent", &self.agent)],
                    "",
                )
                .await?;
            self.user = match serde_json::from_str::<Json>(&response) {
                Err(_) | Ok(Json::Null) => Map::new(),
                Ok(Json::Object(map)) => map,
                Ok(Json::Array(items)) => items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
                Ok(_) => return Err(Failure::Server(Error::internal("Invalid OAuth2 profile."))),
            };
        }
        match self.user.get(key) {
            None | Some(Json::Null) => Ok(String::new()),
            Some(Json::Array(_) | Json::Object(_)) => Err(Failure::Server(Error::internal("Invalid OAuth2 profile."))),
            Some(value) => Ok(text(value)),
        }
    }
}

#[async_trait]
impl Provider for Reddit {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let params = query(&[
            ("response_type", Some("code")),
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("duration", Some("permanent")),
            ("scope", Some(&self.base.scope())),
            ("state", Some(&self.base.state_json())),
        ]);
        format!("https://www.reddit.com/api/v1/authorize?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let body = query(&[
                ("grant_type", Some("authorization_code")),
                ("redirect_uri", Some(&self.base.callback)),
                ("code", Some(code)),
            ]);
            self.exchange(&body).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        let body = query(&[("grant_type", Some("refresh_token")), ("refresh_token", Some(refresh))]);
        self.exchange(&body).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        self.attribute(token, "id").await
    }

    async fn user_email(&mut self, _token: &str) -> Outcome<String> {
        Ok(String::new())
    }

    async fn is_email_verified(&mut self, _token: &str) -> Outcome<bool> {
        Ok(false)
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        self.attribute(token, "name").await
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let photo = self.attribute(token, "icon_img").await?;
        Ok(php_std::encoding::html_entity_decode(&photo))
    }
}
