//! Tradeshift and Vipps each register separate production and sandbox providers.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, urlencode};

#[derive(Clone, Copy)]
pub(crate) enum Service {
    Tradeshift,
    TradeshiftBox,
    Vipps,
    VippsSandbox,
}

impl Service {
    fn origin(self) -> &'static str {
        match self {
            Self::Tradeshift => "https://api.tradeshift.com",
            Self::TradeshiftBox => "https://api-sandbox.tradeshift.com",
            Self::Vipps => "https://api.vipps.no",
            Self::VippsSandbox => "https://apitest.vipps.no",
        }
    }

    fn vipps(self) -> bool {
        matches!(self, Self::Vipps | Self::VippsSandbox)
    }
}

pub(crate) struct Adapter {
    service: Service,
    base: OAuth2,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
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
        let defaults: &[&str] = if service.vipps() { &["openid", "name", "email"] } else { &["openid", "offline"] };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, payload: &str) -> Outcome<()> {
        let (path, credentials) = if self.service.vipps() {
            (
                "/access-management-1.0/access/oauth2/token",
                format!("{}:{}", urlencode(&self.base.app_id), urlencode(&self.base.app_secret)),
            )
        } else {
            ("/tradeshift/auth/token", format!("{}:{}", self.base.app_id, self.base.app_secret))
        };
        let endpoint = format!("{}{path}", self.service.origin());
        let authorization = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let answer = self.base.request(POST, &endpoint, &[("Authorization", &authorization)], payload).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let origin = self.service.origin();
            self.user = if self.service.vipps() {
                let url = format!("{origin}/vipps-userinfo-api/userinfo");
                let bearer = format!("Bearer {}", urlencode(token));
                let answer = self.base.request(GET, &url, &[("Authorization", &bearer)], "").await?;
                // Vipps defaults a null decode to an empty array, but rejects scalar profiles.
                match serde_json::from_str::<Json>(&answer) {
                    Err(_) | Ok(Json::Null) => Map::new(),
                    Ok(Json::Object(map)) => map,
                    Ok(Json::Array(items)) => {
                        items.into_iter().enumerate().map(|(i, value)| (i.to_string(), value)).collect()
                    }
                    Ok(_) => return Err(Failure::Server(Error::internal("Invalid OAuth2 profile."))),
                }
            } else {
                let url = format!("{origin}/tradeshift/rest/external/account/info/user");
                let bearer = format!("Bearer {token}");
                let headers = [
                    ("Content-Type", "application/json"),
                    ("Accept", "application/json"),
                    ("Authorization", bearer.as_str()),
                ];
                let answer = self.base.request(GET, &url, &headers, "").await?;
                assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 profile.")))?
            };
        }
        Ok(&self.user)
    }

    async fn attribute(&mut self, token: &str, key: &str) -> Outcome<String> {
        let user = self.profile(token).await?;
        if matches!(user.get(key), Some(Json::Array(_) | Json::Object(_))) {
            return Err(Failure::Server(Error::internal("Invalid OAuth2 profile field.")));
        }
        Ok(field(user, key))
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
        let scopes = self.base.scope();
        let scope = ("scope", Some(scopes.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        let (path, params) = if self.service.vipps() {
            (
                "/access-management-1.0/access/oauth2/auth",
                query(&[response, client, ("redirect_uri", Some(&self.base.callback)), scope, state]),
            )
        } else {
            let callback = self.base.callback.replace("localhost", "127.0.0.1");
            ("/tradeshift/auth/login", query(&[response, client, scope, ("redirect_uri", Some(&callback)), state]))
        };
        format!("{}{path}?{params}", self.service.origin())
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let redirect = self.service.vipps().then_some(self.base.callback.as_str());
            let payload =
                query(&[("grant_type", Some("authorization_code")), ("redirect_uri", redirect), ("code", Some(code))]);
            self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        let payload = query(&[("grant_type", Some("refresh_token")), ("refresh_token", Some(refresh))]);
        self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let key = if self.service.vipps() { "sub" } else { "Id" };
        self.attribute(token, key).await
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        let key = if self.service.vipps() { "email" } else { "Username" };
        self.attribute(token, key).await
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(self.service.vipps() && is_true(self.profile(token).await?.get("email_verified")))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        if self.service.vipps() {
            return self.attribute(token, "name").await;
        }
        let user = self.profile(token).await?;
        Ok(format!("{} {}", field(user, "FirstName"), field(user, "LastName")))
    }
}
