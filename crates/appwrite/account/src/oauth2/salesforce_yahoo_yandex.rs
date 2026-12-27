//! Salesforce, Yahoo and Yandex use Basic authentication for token requests
//! and decode HTML entities before reading the callback state.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, is_true, query, text, urlencode};

#[derive(Clone, Copy)]
pub(crate) enum Service {
    Salesforce,
    Yahoo,
    Yandex,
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
        Some(value) => Ok(text(value)),
    }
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
        let defaults: &[&str] = match service {
            Service::Salesforce => &["openid", "profile"],
            Service::Yahoo => &["openid", "profile", "email"],
            Service::Yandex => &[],
        };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    fn prompt(&self) -> String {
        match self.base.app_secret_object().get("prompt") {
            Some(Json::Array(items)) => items.iter().map(text).collect::<Vec<_>>().join(" "),
            Some(Json::Object(items)) => items.values().map(text).collect::<Vec<_>>().join(" "),
            _ => String::new(),
        }
    }

    async fn exchange(&mut self, values: &str) -> Outcome<()> {
        let (endpoint, secret) = match self.service {
            Service::Salesforce => ("https://login.salesforce.com/services/oauth2/token", self.base.client_secret()),
            Service::Yahoo => ("https://api.login.yahoo.com/oauth2/get_token", self.base.app_secret.clone()),
            Service::Yandex => ("https://oauth.yandex.com/token", self.base.app_secret.clone()),
        };
        let credentials = format!("{}:{secret}", self.base.app_id);
        let authorization = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let answer = self.base.request(POST, endpoint, &[("Authorization", &authorization)], values).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let token = urlencode(token);
            let answer = match self.service {
                Service::Salesforce => {
                    let url = format!("https://login.salesforce.com/services/oauth2/userinfo?access_token={token}");
                    self.base.request(GET, &url, &[], "").await?
                }
                Service::Yahoo => {
                    let bearer = format!("Bearer {token}");
                    self.base
                        .request(
                            GET,
                            "https://api.login.yahoo.com/openid/v1/userinfo",
                            &[("Authorization", &bearer)],
                            "",
                        )
                        .await?
                }
                Service::Yandex => {
                    let url = format!("https://login.yandex.ru/info?format=json&oauth_token={token}");
                    self.base.request(GET, &url, &[], "").await?
                }
            };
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

    fn parse_state(&mut self, state: &str, _signing_keys: &[String]) -> Option<Map<String, Json>> {
        assoc(&php_std::encoding::html_entity_decode(state))
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let response = ("response_type", Some("code"));
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let callback = ("redirect_uri", Some(self.base.callback.as_str()));
        let scopes = self.base.scope();
        let scope = ("scope", Some(scopes.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        let (url, params) = match self.service {
            Service::Salesforce => {
                let prompt = self.prompt();
                let prompt = ("prompt", (!prompt.is_empty() && prompt != "0").then_some(prompt.as_str()));
                (
                    "https://login.salesforce.com/services/oauth2/authorize",
                    query(&[response, client, callback, scope, state, prompt]),
                )
            }
            Service::Yahoo => {
                ("https://api.login.yahoo.com/oauth2/request_auth", query(&[response, client, scope, callback, state]))
            }
            Service::Yandex => ("https://oauth.yandex.com/authorize", query(&[response, client, scope, state])),
        };
        format!("{url}?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let code = ("code", Some(code));
            let grant = ("grant_type", Some("authorization_code"));
            let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
            let values = match self.service {
                Service::Salesforce => query(&[code, redirect, grant]),
                Service::Yahoo => query(&[code, grant, redirect]),
                Service::Yandex => query(&[code, grant]),
            };
            self.exchange(&values).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        // Yandex.php sends authorization_code for refresh as well.
        let grant = if matches!(self.service, Service::Yandex) { "authorization_code" } else { "refresh_token" };
        self.exchange(&query(&[("refresh_token", Some(refresh)), ("grant_type", Some(grant))])).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Salesforce => "user_id",
            Service::Yahoo => "sub",
            Service::Yandex => "id",
        };
        attribute(self.profile(token).await?.get(key))
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        let key = if matches!(self.service, Service::Yandex) { "default_email" } else { "email" };
        attribute(self.profile(token).await?.get(key))
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(!matches!(self.service, Service::Yandex) && is_true(self.profile(token).await?.get("email_verified")))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let key = if matches!(self.service, Service::Yandex) { "display_name" } else { "name" };
        attribute(self.profile(token).await?.get(key))
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        if !matches!(service, Service::Yandex) {
            return attribute(user.get("picture"));
        }
        if !empty(user.get("is_avatar_empty")) {
            return Ok(String::new());
        }
        match user.get("default_avatar_id") {
            None | Some(Json::Null) => Ok(String::new()),
            Some(Json::String(id)) if id.is_empty() => Ok(String::new()),
            Some(id) => Ok(format!("https://avatars.yandex.net/get-yapic/{}/islands-200", text(id))),
        }
    }
}
