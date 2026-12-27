//! PayPal and PayPal Sandbox use fixed endpoints and JSON state.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, is_true, query, urlencode};

#[derive(Clone, Copy)]
pub(crate) enum Service {
    PayPal,
    PayPalSandbox,
}

pub(crate) struct Adapter {
    service: Service,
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

// Paypal.php filters on a literal true and then reads key 0 without reindexing.
fn paypal_email(emails: Option<&Json>) -> Outcome<String> {
    let Some(emails) = emails.filter(|value| !value.is_null()) else {
        return Ok(String::new());
    };
    let mut primary = false;
    let mut check = |email: &Json| -> Outcome<()> {
        if email.is_string() {
            return Err(invalid_profile());
        }
        primary |= email.get("primary") == Some(&Json::Bool(true));
        Ok(())
    };
    match emails {
        Json::Array(items) => items.iter().try_for_each(&mut check)?,
        Json::Object(items) => items.values().try_for_each(&mut check)?,
        _ => return Err(invalid_profile()),
    }
    if !primary {
        return Ok(String::new());
    }
    let email = emails
        .pointer("/0")
        .filter(|item| item.get("primary") == Some(&Json::Bool(true)))
        .and_then(|item| item.get("value"))
        .filter(|value| !value.is_null())
        .ok_or_else(invalid_profile)?;
    attribute(Some(email))
}

impl Adapter {
    pub(crate) fn new(
        service: Service,
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let defaults = &["openid", "profile", "email"];
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, field: &str, value: &str, grant: &str) -> Outcome<()> {
        let token = (field, Some(value));
        let grant = ("grant_type", Some(grant));
        let endpoint = if matches!(self.service, Service::PayPalSandbox) {
            "https://api.sandbox.paypal.com/v1/oauth2/token"
        } else {
            "https://api.paypal.com/v1/oauth2/token"
        };
        let credentials = format!("{}:{}", self.base.app_id, self.base.app_secret);
        let authorization = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let answer =
            self.base.request(POST, endpoint, &[("Authorization", &authorization)], &query(&[token, grant])).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let endpoint = match self.service {
                Service::PayPal => "https://api.paypal.com/v1/identity/oauth2/userinfo?schema=paypalv1.1",
                Service::PayPalSandbox => {
                    "https://api.sandbox.paypal.com/v1/identity/oauth2/userinfo?schema=paypalv1.1"
                }
            };
            let bearer = format!("Bearer {}", urlencode(token));
            let headers = [("Authorization", bearer.as_str()), ("Content-Type", "application/json")];
            let answer = self.base.request(GET, endpoint, &headers, "").await?;
            self.user = assoc(&answer).ok_or_else(invalid_profile)?;
        }
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Adapter {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let response = ("response_type", Some("code"));
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        let endpoint = if matches!(self.service, Service::PayPalSandbox) {
            "https://www.sandbox.paypal.com/connect/"
        } else {
            "https://www.paypal.com/connect/"
        };
        let params = query(&[
            ("flowEntry", Some("static")),
            response,
            client,
            ("scope", Some(&self.base.scope())),
            ("redirect_uri", Some(&self.base.callback.replace("localhost", "127.0.0.1"))),
            state,
        ]);
        format!("{endpoint}?{params}")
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
        attribute(self.profile(token).await?.get("payer_id"))
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        paypal_email(self.profile(token).await?.get("emails"))
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(is_true(self.profile(token).await?.get("verified_account")))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        attribute(self.profile(token).await?.get("name"))
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        attribute(self.profile(token).await?.get("picture"))
    }
}
