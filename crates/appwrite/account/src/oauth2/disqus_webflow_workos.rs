//! Disqus and Webflow load a separate profile. WorkOS includes the user in its token response.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, text};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Disqus,
    Webflow,
    WorkOS,
}

const WORKOS_TOKEN: &str = "https://api.workos.com/user_management/authenticate";

pub(crate) struct Adapter {
    service: Service,
    base: OAuth2,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

fn profile_array(value: Json) -> Outcome<Map<String, Json>> {
    match value {
        Json::Object(map) => Ok(map),
        Json::Array(items) => Ok(items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()),
        _ => Err(Failure::Server(Error::internal("Invalid OAuth2 profile."))),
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
            Service::Disqus => &["read", "email"],
            Service::Webflow => &["authorized_user:read"],
            Service::WorkOS => &[],
        };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, endpoint: &str, payload: &str) -> Outcome<()> {
        let answer = self.base.request(POST, endpoint, &[], payload).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            self.user = match self.service {
                Service::WorkOS => return Ok(&self.user),
                Service::Webflow => {
                    let bearer = format!("Bearer {token}");
                    let answer = self
                        .base
                        .request(
                            GET,
                            "https://api.webflow.com/v2/token/authorized_by",
                            &[("Authorization", &bearer)],
                            "",
                        )
                        .await?;
                    assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 profile.")))?
                }
                Service::Disqus => {
                    let params = query(&[
                        ("access_token", Some(token)),
                        ("api_key", Some(&self.base.app_id)),
                        ("api_secret", Some(&self.base.app_secret)),
                    ]);
                    let endpoint = format!("https://disqus.com/api/3.0/users/details.json?{params}");
                    let answer = self.base.request(GET, &endpoint, &[], "").await?;
                    profile_array(assoc(&answer).and_then(|mut data| data.remove("response")).unwrap_or_default())?
                }
            };
        }
        Ok(&self.user)
    }

    async fn attribute(&mut self, token: &str, key: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        match user.get(key) {
            None | Some(Json::Null) if service != Service::Disqus => Ok(String::new()),
            Some(value @ (Json::Bool(_) | Json::Number(_) | Json::String(_))) => Ok(text(value)),
            _ => Err(Failure::Server(Error::internal("Invalid OAuth2 profile field."))),
        }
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
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        let (endpoint, params) = match self.service {
            Service::Disqus => (
                "https://disqus.com/api/oauth/2.0/authorize/",
                query(&[response, client, state, redirect, ("scope", Some(&self.base.scopes.join(",")))]),
            ),
            Service::Webflow => (
                "https://webflow.com/oauth/authorize",
                query(&[response, client, redirect, ("scope", Some(&self.base.scope())), state]),
            ),
            Service::WorkOS => (
                "https://api.workos.com/user_management/authorize",
                query(&[response, client, redirect, ("provider", Some("authkit")), state]),
            ),
        };
        format!("{endpoint}?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let client = ("client_id", Some(self.base.app_id.as_str()));
            let secret = ("client_secret", Some(self.base.app_secret.as_str()));
            let grant = ("grant_type", Some("authorization_code"));
            let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
            let code = ("code", Some(code));
            let (endpoint, payload) = match self.service {
                Service::Disqus => (
                    "https://disqus.com/api/oauth/2.0/access_token/",
                    query(&[grant, client, secret, redirect, code, ("scope", Some(&self.base.scope()))]),
                ),
                Service::Webflow => {
                    ("https://api.webflow.com/oauth/access_token", query(&[grant, client, secret, redirect, code]))
                }
                Service::WorkOS => (WORKOS_TOKEN, query(&[grant, client, secret, code])),
            };
            self.exchange(endpoint, &payload).await?;
            if self.service == Service::WorkOS {
                self.user = match self.tokens.get("user") {
                    None | Some(Json::Null) => Map::new(),
                    Some(user) => profile_array(user.clone())?,
                };
            }
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, token: &str) -> Outcome<Map<String, Json>> {
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let secret = ("client_secret", Some(self.base.app_secret.as_str()));
        let grant = ("grant_type", Some("refresh_token"));
        let refresh = ("refresh_token", Some(token));
        match self.service {
            Service::Webflow => {
                self.tokens.insert("refresh_token".into(), Json::String(token.to_owned()));
                return Ok(self.tokens.clone());
            }
            Service::Disqus => {
                self.exchange(
                    "https://disqus.com/api/oauth/2.0/access_token/?",
                    &query(&[grant, refresh, client, secret]),
                )
                .await?
            }
            Service::WorkOS => {
                self.exchange(WORKOS_TOKEN, &query(&[grant, client, secret, refresh])).await?;
                if !empty(self.tokens.get("user")) {
                    self.user = profile_array(self.tokens["user"].clone())?;
                }
            }
        }
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        self.attribute(token, "id").await
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        self.attribute(token, "email").await
    }

    async fn is_email_verified(&mut self, _token: &str) -> Outcome<bool> {
        Ok(self.service == Service::WorkOS && is_true(self.user.get("email_verified")))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        let (first, last) = match service {
            Service::Disqus => return Ok(field(user, "name")),
            Service::WorkOS => ("first_name", "last_name"),
            Service::Webflow => ("firstName", "lastName"),
        };
        Ok(format!("{} {}", field(user, first), field(user, last))
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
            .to_owned())
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        Ok(match self.service {
            Service::Disqus => self
                .profile(token)
                .await?
                .get("avatar")
                .and_then(|data| data.get("permalink"))
                .map(text)
                .unwrap_or_default(),
            Service::WorkOS => field(&self.user, "profile_picture_url"),
            Service::Webflow => String::new(),
        })
    }
}
