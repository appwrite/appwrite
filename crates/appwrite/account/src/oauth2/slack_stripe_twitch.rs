//! Slack, Stripe and Twitch OAuth2 adapters. Stripe identities can only be linked.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, query, urlencode};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Slack,
    Stripe,
    Twitch,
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
            Service::Slack => &["openid", "email", "profile"],
            Service::Stripe => &["read_write"],
            Service::Twitch => &["user:read:email"],
        };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, input: (&str, Option<&str>), grant: &str) -> Outcome<()> {
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let secret = ("client_secret", Some(self.base.app_secret.as_str()));
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let grant = ("grant_type", Some(grant));
        let answer = match self.service {
            Service::Slack => {
                let last = if input.0 == "code" { redirect } else { grant };
                let params = query(&[client, secret, input, last]);
                let endpoint = format!("https://slack.com/api/oauth.v2.access?{params}");
                self.base.request(GET, &endpoint, &[], "").await?
            }
            Service::Stripe => {
                let authorization = format!("Bearer {}", self.base.app_secret);
                self.base
                    .request(
                        POST,
                        "https://connect.stripe.com/oauth/token",
                        &[("Authorization", &authorization)],
                        &query(&[grant, input]),
                    )
                    .await?
            }
            Service::Twitch => {
                let params = if input.0 == "code" {
                    query(&[client, secret, input, grant, redirect])
                } else {
                    query(&[client, secret, input, grant])
                };
                let endpoint = format!("https://id.twitch.tv/oauth2/token?{params}");
                self.base.request(POST, &endpoint, &[], "").await?
            }
        };
        let tokens = assoc(&answer);
        self.tokens = if self.service == Service::Slack {
            nested_array(tokens.and_then(|mut data| data.remove("authed_user")))?
        } else {
            let tokens = tokens.ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
            // Stripe.php assigns the account ID to a typed string on both token paths.
            if self.service == Service::Stripe
                && !matches!(tokens.get("stripe_user_id"), Some(Json::String(_) | Json::Number(_) | Json::Bool(_)))
            {
                return Err(Failure::Server(Error::internal("Invalid Stripe account ID.")));
            }
            tokens
        };
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let bearer = format!("Bearer {}", urlencode(token));
            let auth = ("Authorization", bearer.as_str());
            self.user = match self.service {
                Service::Slack => {
                    let answer = self.base.request(GET, "https://slack.com/api/users.identity", &[auth], "").await?;
                    assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 profile.")))?
                }
                Service::Stripe => {
                    if empty(self.tokens.get("stripe_user_id")) {
                        return Ok(&self.user);
                    }
                    let account = field(&self.tokens, "stripe_user_id");
                    let endpoint = format!("https://api.stripe.com/v1/accounts/{account}");
                    let answer = self.base.request(GET, &endpoint, &[auth], "").await?;
                    assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 profile.")))?
                }
                Service::Twitch => {
                    let client = urlencode(&self.base.app_id);
                    let answer = self
                        .base
                        .request(GET, "https://api.twitch.tv/helix/users", &[auth, ("Client-Id", &client)], "")
                        .await?;
                    nested_array(assoc(&answer).and_then(|data| data.get("data")?.pointer("/0").cloned()))?
                }
            };
        }
        Ok(&self.user)
    }

    async fn attribute(&mut self, token: &str, key: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        if service == Service::Slack {
            return Ok(user
                .get("user")
                .and_then(Json::as_object)
                .map(|profile| field(profile, key))
                .unwrap_or_default());
        }
        Ok(field(user, key))
    }
}

/// PHP assigns the nested value to a typed array, defaulting to [] only for null or absent keys.
fn nested_array(value: Option<Json>) -> Outcome<Map<String, Json>> {
    match value {
        None | Some(Json::Null) => Ok(Map::new()),
        Some(Json::Object(map)) => Ok(map),
        Some(Json::Array(items)) => {
            Ok(items.into_iter().enumerate().map(|(i, value)| (i.to_string(), value)).collect())
        }
        _ => Err(Failure::Server(Error::internal("Invalid OAuth2 response."))),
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
        let scopes = self.base.scope();
        let scope = ("scope", Some(scopes.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        let (endpoint, params) = match self.service {
            Service::Slack => (
                "https://slack.com/oauth/v2/authorize",
                query(&[client, ("user_scope", Some(&scopes)), redirect, state]),
            ),
            Service::Stripe => {
                ("https://connect.stripe.com/oauth/authorize", query(&[response, client, redirect, scope, state]))
            }
            Service::Twitch => (
                "https://id.twitch.tv/oauth2/authorize",
                query(&[response, client, scope, redirect, ("force_verify", Some("1")), state]),
            ),
        };
        format!("{endpoint}?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            self.exchange(("code", Some(code)), "authorization_code").await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        self.exchange(("refresh_token", Some(refresh)), "refresh_token").await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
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
        Ok(false)
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let key = if self.service == Service::Twitch { "display_name" } else { "name" };
        self.attribute(token, key).await
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        match self.service {
            Service::Stripe => Ok(String::new()),
            Service::Twitch => self.attribute(token, "profile_image_url").await,
            Service::Slack => {
                let user = self.profile(token).await?.get("user");
                Ok(["image_512", "image_192", "image_72"]
                    .iter()
                    .find_map(|key| user?.get(*key)?.as_str().filter(|url| !url.is_empty()))
                    .unwrap_or_default()
                    .to_owned())
            }
        }
    }

    fn is_link_only(&self) -> bool {
        self.service == Service::Stripe
    }
}
