//! Amazon, Bitly and Podio sign-in adapters.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, urlencode};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Service {
    Amazon,
    Bitly,
    Podio,
}

pub(crate) struct Adapter {
    service: Service,
    base: OAuth2,
    user: Map<String, Json>,
    tokens: Map<String, Json>,
}

fn invalid_response() -> Failure {
    Failure::Server(Error::internal("Invalid OAuth2 provider response."))
}

fn attribute(value: Option<&Json>) -> Outcome<String> {
    match value {
        Some(Json::Array(_) | Json::Object(_)) => Err(invalid_response()),
        Some(value) => Ok(super::text(value)),
        None => Ok(String::new()),
    }
}

fn entries(value: Option<&Json>) -> Vec<&Json> {
    match value {
        Some(Json::Array(items)) => items.iter().collect(),
        Some(Json::Object(items)) => items.values().collect(),
        _ => Vec::new(),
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
        let defaults: &[&str] = if service == Service::Amazon { &["profile"] } else { &[] };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, user: Map::new(), tokens: Map::new() }
    }

    async fn exchange(&self, payload: &str) -> Outcome<Map<String, Json>> {
        let (url, content_type) = match self.service {
            Service::Amazon => {
                ("https://api.amazon.com/auth/o2/token", "application/x-www-form-urlencoded;charset=UTF-8")
            }
            Service::Bitly => ("https://api-ssl.bitly.com/oauth/access_token", "application/x-www-form-urlencoded"),
            Service::Podio => ("https://api.podio.com/oauth/token", "application/x-www-form-urlencoded"),
        };
        let response = self.base.request(POST, url, &[("Content-Type", content_type)], payload).await?;
        if self.service == Service::Bitly {
            let fields = php_std::encoding::parse_str(response.as_bytes());
            return match php_std::types::Value::Array(fields).to_json() {
                Json::Object(map) => Ok(map),
                Json::Array(items) => Ok(items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()),
                _ => Err(invalid_response()),
            };
        }
        assoc(&response).ok_or_else(invalid_response)
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let encoded = urlencode(token);
            let bearer = format!("Bearer {encoded}");
            let authorization = ("Authorization", bearer.as_str());
            let response = match self.service {
                Service::Amazon => {
                    self.base
                        .request(GET, &format!("https://api.amazon.com/user/profile?access_token={encoded}"), &[], "")
                        .await?
                }
                Service::Bitly => {
                    self.base
                        .request(
                            GET,
                            "https://api-ssl.bitly.com/v4/user",
                            &[authorization, ("Accept", "application/json")],
                            "",
                        )
                        .await?
                }
                Service::Podio => self.base.request(GET, "https://api.podio.com/user", &[authorization], "").await?,
            };
            let mut user = assoc(&response).ok_or_else(invalid_response)?;
            if self.service == Service::Podio {
                let profile =
                    self.base.request(GET, "https://api.podio.com/user/profile", &[authorization], "").await?;
                let name = assoc(&profile).and_then(|mut data| data.remove("name")).unwrap_or(Json::Null);
                user.insert("name".into(), name);
            }
            self.user = user;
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
        let state = self.base.state_json();
        let id = ("client_id", Some(self.base.app_id.as_str()));
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let plain = ("state", Some(state.as_str()));
        match self.service {
            Service::Amazon => format!(
                "https://www.amazon.com/ap/oa?{}",
                query(&[
                    ("response_type", Some("code")),
                    id,
                    ("scope", Some(&self.base.scope())),
                    ("state", Some(&urlencode(&state))),
                    redirect
                ])
            ),
            Service::Bitly => format!("https://bitly.com/oauth/authorize?{}", query(&[id, redirect, plain])),
            Service::Podio => format!("https://podio.com/oauth/authorize?{}", query(&[id, plain, redirect])),
        }
    }

    fn parse_state(&mut self, state: &str, _keys: &[String]) -> Option<Map<String, Json>> {
        if self.service == Service::Amazon {
            // Amazon's login URL encodes the JSON once before building the query.
            let state = php_std::encoding::html_entity_decode(state);
            let decoded = php_std::encoding::urldecode(state.as_bytes());
            return assoc(std::str::from_utf8(&decoded).ok()?);
        }
        assoc(state)
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let id = ("client_id", Some(self.base.app_id.as_str()));
            let secret = ("client_secret", Some(self.base.app_secret.as_str()));
            let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
            let grant = ("grant_type", Some("authorization_code"));
            let code = ("code", Some(code));
            let payload = match self.service {
                Service::Amazon => query(&[code, id, secret, redirect, grant]),
                Service::Bitly => query(&[id, secret, code, redirect, ("state", Some(&self.base.state_json()))]),
                Service::Podio => query(&[grant, code, redirect, id, secret]),
            };
            self.tokens = self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, token: &str) -> Outcome<Map<String, Json>> {
        let id = ("client_id", Some(self.base.app_id.as_str()));
        let secret = ("client_secret", Some(self.base.app_secret.as_str()));
        let grant = ("grant_type", Some("refresh_token"));
        let refresh = ("refresh_token", Some(token));
        let payload = match self.service {
            Service::Amazon => query(&[id, secret, grant, refresh]),
            Service::Bitly => query(&[id, secret, refresh, grant]),
            Service::Podio => query(&[grant, refresh, id, secret]),
        };
        self.tokens = self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(token.into()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        match service {
            Service::Amazon => attribute(user.get("user_id")),
            Service::Bitly => attribute(user.get("login")),
            Service::Podio => Ok(field(user, "user_id")),
        }
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        match service {
            Service::Amazon => attribute(user.get("email")),
            Service::Podio => attribute(user.get("mail")),
            Service::Bitly => {
                // Bitly selects an address only for a literal boolean, unlike its verification flag.
                for email in entries(user.get("emails")) {
                    if email.get("is_verified") == Some(&Json::Bool(true)) {
                        let value = email.get("email").filter(|v| !v.is_null()).ok_or_else(invalid_response)?;
                        return attribute(Some(value));
                    }
                }
                Ok(String::new())
            }
        }
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        match self.service {
            Service::Amazon => Ok(false),
            Service::Bitly => Ok(entries(self.profile(token).await?.get("emails"))
                .iter()
                .any(|entry| is_true(entry.get("is_verified")))),
            Service::Podio => {
                let user = self.profile(token).await?;
                let mails = user.get("mails").filter(|v| v.is_array() || v.is_object()).ok_or_else(invalid_response)?;
                let Some(address) = user.get("mail").and_then(Json::as_str).filter(|s| !s.is_empty()) else {
                    return Ok(false);
                };
                let primary = entries(Some(mails))
                    .into_iter()
                    .find(|entry| entry.get("mail").and_then(Json::as_str) == Some(address));
                Ok(is_true(primary.and_then(|entry| entry.get("verified"))))
            }
        }
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        attribute(self.profile(token).await?.get("name"))
    }
}
