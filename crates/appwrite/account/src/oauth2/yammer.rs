//! Yammer uses fixed endpoints and JSON state.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, query, urlencode};

pub(crate) struct Yammer {
    base: OAuth2,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

fn invalid_profile() -> Failure {
    Failure::Server(Error::internal("Invalid OAuth2 profile."))
}

fn attribute(value: Option<&Json>) -> Outcome<String> {
    match value {
        Some(Json::Array(_) | Json::Object(_)) => Err(invalid_profile()),
        None | Some(Json::Null) => Ok(String::new()),
        Some(value) => Ok(super::text(value)),
    }
}

impl Yammer {
    pub(crate) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&[], app_id, app_secret, callback, state, scopes);
        Self { base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, field: &str, value: &str, grant: &str) -> Outcome<()> {
        let token = (field, Some(value));
        let grant = ("grant_type", Some(grant));
        let body = query(&[
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&self.base.app_secret)),
            token,
            grant,
        ]);
        let answer = self.base.request(POST, "https://www.yammer.com/oauth2/access_token?", &[], &body).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let endpoint = "https://www.yammer.com/api/v1/users/current.json";
            let bearer = format!("Bearer {}", urlencode(token));
            let headers = [("Authorization", bearer.as_str())];
            let answer = self.base.request(GET, endpoint, &headers, "").await?;
            self.user = assoc(&answer).ok_or_else(invalid_profile)?;
        }
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Yammer {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let response = ("response_type", Some("code"));
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        let params = query(&[client, response, ("redirect_uri", Some(&self.base.callback)), state]);
        // Yammer.php appends oauth2/authorize to a base that already contains oauth2/.
        format!("https://www.yammer.com/oauth2/oauth2/authorize?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            self.exchange("code", code, "authorization_code").await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        self.exchange("refresh_token", refresh_token, "refresh_token").await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        attribute(self.profile(token).await?.get("id"))
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        attribute(self.profile(token).await?.get("email"))
    }

    async fn is_email_verified(&mut self, _token: &str) -> Outcome<bool> {
        Ok(false)
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        attribute(self.profile(token).await?.get("full_name"))
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        attribute(self.profile(token).await?.get("mugshot_url"))
    }
}
