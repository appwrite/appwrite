//! Bitbucket sign-in uses Basic authentication for token requests and Bearer for profile reads.
use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query};

const TOKEN: &str = "https://bitbucket.org/site/oauth2/access_token";
const PROFILE: &str = "https://api.bitbucket.org/2.0/user";

pub(super) struct Bitbucket {
    base: OAuth2,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

impl Bitbucket {
    pub(super) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&[], app_id, app_secret, callback, state, scopes);
        Self { base, tokens: Map::new(), user: Map::new() }
    }

    fn array(answer: &str) -> Outcome<Map<String, Json>> {
        assoc(answer).ok_or_else(|| Failure::Server(Error::internal("Bitbucket did not answer JSON.")))
    }

    async fn exchange(&self, payload: &str) -> Outcome<Map<String, Json>> {
        let credentials = format!("{}:{}", self.base.app_id, self.base.app_secret);
        let authorization = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let answer = self.base.request(POST, TOKEN, &[("Authorization", &authorization)], payload).await?;
        Self::array(&answer)
    }

    async fn user(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let bearer = format!("Bearer {access_token}");
            let headers = [("Authorization", bearer.as_str())];
            let answer = self.base.request(GET, PROFILE, &headers, "").await?;
            self.user = Self::array(&answer)?;
            let emails = self.base.request(GET, &format!("{PROFILE}/emails"), &headers, "").await?;
            // Bitbucket.php selects the first confirmed address in response order.
            if let Some(emails) = assoc(&emails) {
                let values = match emails.get("values") {
                    Some(Json::Array(items)) => items.iter().collect::<Vec<_>>(),
                    Some(Json::Object(items)) => items.values().collect(),
                    _ => Vec::new(),
                };
                for email in values {
                    if !empty(email.get("is_confirmed")) {
                        self.user.insert("email".into(), email["email"].clone());
                        self.user.insert("is_confirmed".into(), email["is_confirmed"].clone());
                        break;
                    }
                }
            }
        }
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Bitbucket {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let params = query(&[
            ("response_type", Some("code")),
            ("client_id", Some(&self.base.app_id)),
            ("scope", Some(&self.base.scope())),
            ("state", Some(&self.base.state_json())),
        ]);
        format!("https://bitbucket.org/site/oauth2/authorize?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let payload = query(&[("code", Some(code)), ("grant_type", Some("authorization_code"))]);
            self.tokens = self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let payload = query(&[("grant_type", Some("refresh_token")), ("refresh_token", Some(refresh_token))]);
        self.tokens = self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "uuid"))
    }
    async fn user_email(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "email"))
    }
    async fn is_email_verified(&mut self, access_token: &str) -> Outcome<bool> {
        Ok(is_true(self.user(access_token).await?.get("is_confirmed")))
    }
    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "display_name"))
    }
    async fn user_photo(&mut self, access_token: &str) -> Outcome<String> {
        Ok(self
            .user(access_token)
            .await?
            .get("links")
            .and_then(|links| links.pointer("/avatar/href"))
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned())
    }
}
