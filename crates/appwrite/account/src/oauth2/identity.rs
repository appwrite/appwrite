//! Atlassian, Patreon and TikTok exchange a form for tokens and read a single profile.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Exception, Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, urlencode};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Atlassian,
    Patreon,
    TikTok,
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
        let defaults: &[&str] = match service {
            Service::Atlassian => &["read:me", "offline_access"],
            Service::Patreon => &["identity", "identity[email]"],
            Service::TikTok => &["user.info.basic"],
        };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, payload: &str) -> Outcome<()> {
        let (endpoint, headers): (_, &[(&str, &str)]) = match self.service {
            Service::Atlassian => ("https://auth.atlassian.com/oauth/token", &[]),
            Service::Patreon => ("https://www.patreon.com/api/oauth2/token", &[]),
            Service::TikTok => ("https://open.tiktokapis.com/v2/oauth/token/", &[("Cache-Control", "no-cache")]),
        };
        let answer = self.base.request(POST, endpoint, headers, payload).await?;
        self.tokens = if self.service == Service::TikTok {
            assoc(&answer)
                .filter(|map| map.get("error").is_none_or(Json::is_null))
                .ok_or_else(|| Exception::new(&answer, 400))?
        } else {
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?
        };
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let (endpoint, token) = match self.service {
                Service::Atlassian => ("https://api.atlassian.com/me", urlencode(token)),
                Service::Patreon => (
                    "https://www.patreon.com/api/oauth2/v2/identity?fields%5Buser%5D=full_name%2Cemail%2Cimage_url%2Cis_email_verified",
                    urlencode(token),
                ),
                Service::TikTok => (
                    "https://open.tiktokapis.com/v2/user/info/?fields=open_id%2Cunion_id%2Cdisplay_name%2Cavatar_url",
                    token.to_owned(),
                ),
            };
            let bearer = format!("Bearer {token}");
            let answer = self.base.request(GET, endpoint, &[("Authorization", &bearer)], "").await?;
            let mut profile = serde_json::from_str::<Json>(&answer).unwrap_or_default();
            if self.service == Service::TikTok {
                profile = profile.pointer_mut("/data/user").map(Json::take).unwrap_or_default();
            }
            self.user = match profile {
                Json::Object(user) => user,
                Json::Array(items) => items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
                _ if self.service == Service::TikTok => {
                    return Err(Exception::new("TikTok did not return valid user information.", 400).into());
                }
                // Atlassian and Patreon default a null decode to an empty typed array.
                Json::Null => Map::new(),
                _ => return Err(Failure::Server(Error::internal("Invalid OAuth2 profile."))),
            };
        }
        Ok(&self.user)
    }

    async fn attribute(&mut self, token: &str, key: &str) -> Outcome<Option<&Json>> {
        let service = self.service;
        let user = self.profile(token).await?;
        Ok(if service == Service::Patreon {
            user.get("data").and_then(|data| data.get("attributes")).and_then(|attrs| attrs.get(key))
        } else {
            user.get(key)
        })
    }

    async fn attribute_text(&mut self, token: &str, key: &str) -> Outcome<String> {
        Ok(self.attribute(token, key).await?.map(super::text).unwrap_or_default())
    }
}

#[async_trait]
impl Provider for Adapter {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let response = ("response_type", Some("code"));
        let id = Some(self.base.app_id.as_str());
        let client = ("client_id", id);
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let scopes = self.base.scope();
        let scope = ("scope", Some(scopes.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        let (endpoint, params) = match self.service {
            Service::Atlassian => (
                "https://auth.atlassian.com/authorize",
                query(&[
                    ("audience", Some("api.atlassian.com")),
                    client,
                    redirect,
                    response,
                    ("prompt", Some("consent")),
                    scope,
                    state,
                ]),
            ),
            Service::Patreon => {
                ("https://www.patreon.com/oauth2/authorize", query(&[response, client, redirect, scope, state]))
            }
            Service::TikTok => (
                "https://www.tiktok.com/v2/auth/authorize/",
                query(&[("client_key", id), response, ("scope", Some(&self.base.scopes.join(","))), redirect, state]),
            ),
        };
        format!("{endpoint}?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let id = Some(self.base.app_id.as_str());
            let secret = ("client_secret", Some(self.base.app_secret.as_str()));
            let grant = ("grant_type", Some("authorization_code"));
            let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
            let code = ("code", Some(code));
            let payload = if self.service == Service::TikTok {
                query(&[("client_key", id), secret, code, grant, redirect])
            } else {
                query(&[grant, ("client_id", id), secret, redirect, code])
            };
            self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, token: &str) -> Outcome<Map<String, Json>> {
        let id = Some(self.base.app_id.as_str());
        let secret = ("client_secret", Some(self.base.app_secret.as_str()));
        let grant = ("grant_type", Some("refresh_token"));
        let refresh = ("refresh_token", Some(token));
        let payload = if self.service == Service::TikTok {
            query(&[("client_key", id), secret, grant, refresh])
        } else {
            query(&[grant, ("client_id", id), secret, refresh])
        };
        self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        Ok(match service {
            Service::Atlassian => field(user, "account_id"),
            Service::Patreon => user.get("data").and_then(|data| data.get("id")).map(super::text).unwrap_or_default(),
            Service::TikTok => field(user, "open_id"),
        })
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        if self.service == Service::TikTok {
            return Ok(String::new());
        }
        self.attribute_text(token, "email").await
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        let key = match self.service {
            Service::Atlassian => "email_verified",
            Service::Patreon => "is_email_verified",
            Service::TikTok => return Ok(false),
        };
        Ok(is_true(self.attribute(token, key).await?))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Atlassian => "name",
            Service::Patreon => "full_name",
            Service::TikTok => "display_name",
        };
        self.attribute_text(token, key).await
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Atlassian => "picture",
            Service::Patreon => "image_url",
            Service::TikTok => "avatar_url",
        };
        self.attribute_text(token, key).await
    }
}
