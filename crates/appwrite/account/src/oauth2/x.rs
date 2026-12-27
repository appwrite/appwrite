//! X (OAuth2/X.php). Only a confirmed email is returned by the profile endpoint.

use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, pkce, query};

const TOKEN: &str = "https://api.x.com/2/oauth2/token";
const PROFILE: &str = "https://api.x.com/2/users/me?user.fields=confirmed_email,profile_image_url";

pub(super) struct X {
    base: OAuth2,
    verifier: Option<String>,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

impl X {
    pub(super) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(
            &["tweet.read", "users.read", "users.email", "offline.access"],
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        );
        Self { base, verifier: None, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&self, payload: &str) -> Outcome<Map<String, Json>> {
        let credentials = format!("{}:{}", self.base.app_id, self.base.app_secret);
        let authorization = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let headers =
            [("Authorization", authorization.as_str()), ("Content-Type", "application/x-www-form-urlencoded")];
        let response = self.base.request(POST, TOKEN, &headers, payload).await?;
        Ok(assoc(&response).unwrap_or_default())
    }

    async fn profile(&mut self, access_token: &str, name: &str) -> Outcome<String> {
        if self.user.is_empty() {
            let bearer = format!("Bearer {access_token}");
            let response = self.base.request(GET, PROFILE, &[("Authorization", &bearer)], "").await?;
            self.user = assoc(&response).unwrap_or_default();
        }
        Ok(self.user.get("data").and_then(Json::as_object).map(|data| field(data, name)).unwrap_or_default())
    }
}

#[async_trait]
impl Provider for X {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, signing_key: &str) -> String {
        let mut state = self.base.state.clone();
        let challenge = pkce::challenge(&mut state, signing_key);
        let params = query(&[
            ("response_type", Some("code")),
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("scope", Some(&self.base.scope())),
            ("state", Some(&pkce::encode_state(state))),
            ("code_challenge", Some(&challenge)),
            ("code_challenge_method", Some("S256")),
        ]);
        format!("https://x.com/i/oauth2/authorize?{params}")
    }

    fn parse_state(&mut self, state: &str, signing_keys: &[String]) -> Option<Map<String, Json>> {
        let mut parsed = pkce::decode_state(state)?;
        self.verifier = pkce::restore(&mut parsed, signing_keys);
        Some(parsed)
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            // Match PHP when state did not restore a verifier. Never send an empty verifier.
            let verifier = self.verifier.get_or_insert_with(pkce::fresh_verifier);
            let payload = query(&[
                ("code", Some(code)),
                ("client_id", Some(&self.base.app_id)),
                ("grant_type", Some("authorization_code")),
                ("redirect_uri", Some(&self.base.callback)),
                ("code_verifier", Some(verifier)),
            ]);
            self.tokens = self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let payload = query(&[
            ("client_id", Some(&self.base.app_id)),
            ("refresh_token", Some(refresh_token)),
            ("grant_type", Some("refresh_token")),
        ]);
        self.tokens = self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, access_token: &str) -> Outcome<String> {
        self.profile(access_token, "id").await
    }

    async fn user_email(&mut self, access_token: &str) -> Outcome<String> {
        self.profile(access_token, "confirmed_email").await
    }

    async fn is_email_verified(&mut self, access_token: &str) -> Outcome<bool> {
        let email = self.user_email(access_token).await?;
        Ok(!email.is_empty() && email != "0")
    }

    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        self.profile(access_token, "name").await
    }

    async fn user_photo(&mut self, access_token: &str) -> Outcome<String> {
        self.profile(access_token, "profile_image_url").await
    }
}
