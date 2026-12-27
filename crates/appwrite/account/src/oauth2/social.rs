//! Facebook and Instagram sign-in. Instagram exchanges its initial token for
//! a long-lived token and uses that token for subsequent refreshes.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Exception, Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, query, urlencode};

#[derive(Clone, Copy)]
pub(crate) enum Service {
    Facebook,
    Instagram,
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

fn instagram_token(answer: &str, initial: bool) -> Outcome<Map<String, Json>> {
    let mut tokens = assoc(answer).ok_or_else(|| Exception::new(answer, 424))?;
    if initial && let Some(data) = tokens.get("data") {
        // PHP indexes a nonempty string at zero as well. That byte cannot be a token map.
        if data.as_str().is_some_and(|s| !s.is_empty()) {
            return Err(Exception::new(answer, 424).into());
        }
        if let Some(first) = data.pointer("/0").filter(|v| !v.is_null()) {
            tokens = first.as_object().cloned().ok_or_else(|| Exception::new(answer, 424))?;
        }
    }
    if empty(tokens.get("access_token")) {
        return Err(Exception::new(answer, 424).into());
    }
    Ok(tokens)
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
        let scope = match service {
            Service::Facebook => "email",
            Service::Instagram => "instagram_business_basic",
        };
        let base = OAuth2::new(&[scope], app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn facebook_tokens(&self, code: Option<&str>, refresh: Option<&str>) -> Outcome<Map<String, Json>> {
        let params = query(&[
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("client_secret", Some(&self.base.app_secret)),
            ("code", code),
            ("refresh_token", refresh),
            ("grant_type", refresh.map(|_| "refresh_token")),
        ]);
        let url = format!("https://graph.facebook.com/v2.8/oauth/access_token?{params}");
        let answer = self.base.request(GET, &url, &[], "").await?;
        assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))
    }

    async fn instagram_long_lived(&self, url: &str) -> Outcome<Map<String, Json>> {
        let answer = self.base.request(GET, url, &[], "").await?;
        let mut tokens = instagram_token(&answer, false)?;
        tokens.insert("refresh_token".into(), tokens["access_token"].clone());
        Ok(tokens)
    }

    async fn instagram_exchange(&self, code: &str) -> Outcome<Map<String, Json>> {
        let body = query(&[
            ("grant_type", Some("authorization_code")),
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&self.base.app_secret)),
            ("redirect_uri", Some(&self.base.callback)),
            ("code", Some(code)),
        ]);
        let answer = self.base.request(POST, "https://api.instagram.com/oauth/access_token", &[], &body).await?;
        let tokens = instagram_token(&answer, true)?;
        // Preserve the decoded value for http_build_query, including indexed fields.
        let params = php_std::encoding::http_build_query(
            &serde_json::json!({
                "grant_type": "ig_exchange_token",
                "client_secret": self.base.app_secret,
                "access_token": tokens["access_token"],
            }),
            b"",
            None,
            php_std::encoding::QueryEncoding::Rfc1738,
        );
        let params = String::from_utf8_lossy(&params);
        self.instagram_long_lived(&format!("https://graph.instagram.com/access_token?{params}")).await
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let url = match self.service {
                Service::Facebook => format!(
                    "https://graph.facebook.com/v2.8/me?fields=email,name,picture&access_token={}",
                    urlencode(token)
                ),
                Service::Instagram => {
                    let params = query(&[
                        ("fields", Some("user_id,username,name,profile_picture_url")),
                        ("access_token", Some(token)),
                    ]);
                    format!("https://graph.instagram.com/me?{params}")
                }
            };
            let answer = self.base.request(GET, &url, &[], "").await?;
            self.user = match assoc(&answer) {
                Some(user) => user,
                None if matches!(self.service, Service::Instagram)
                    && matches!(serde_json::from_str::<Json>(&answer), Err(_) | Ok(Json::Null)) =>
                {
                    Map::new()
                }
                None => return Err(invalid_profile()),
            };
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
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let encoded = self.base.state_json();
        let state = ("state", Some(encoded.as_str()));
        match self.service {
            Service::Facebook => {
                let params = query(&[client, redirect, ("scope", Some(&self.base.scope())), state]);
                format!("https://www.facebook.com/v2.8/dialog/oauth?{params}")
            }
            Service::Instagram => {
                let params = query(&[
                    ("response_type", Some("code")),
                    client,
                    redirect,
                    ("scope", Some(&self.base.scopes.join(","))),
                    state,
                ]);
                format!("https://www.instagram.com/oauth/authorize?{params}")
            }
        }
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            self.tokens = match self.service {
                Service::Facebook => self.facebook_tokens(Some(code), None).await?,
                Service::Instagram => self.instagram_exchange(code).await?,
            };
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        self.tokens = match self.service {
            Service::Facebook => {
                let mut tokens = self.facebook_tokens(None, Some(refresh)).await?;
                if empty(tokens.get("refresh_token")) {
                    tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
                }
                tokens
            }
            Service::Instagram => {
                let params = query(&[("grant_type", Some("ig_refresh_token")), ("access_token", Some(refresh))]);
                self.instagram_long_lived(&format!("https://graph.instagram.com/refresh_access_token?{params}")).await?
            }
        };
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        match self.service {
            Service::Facebook => attribute(self.profile(token).await?.get("id")),
            Service::Instagram => Ok(field(self.profile(token).await?, "user_id")),
        }
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        match self.service {
            Service::Facebook => attribute(self.profile(token).await?.get("email")),
            Service::Instagram => Ok(String::new()),
        }
    }

    async fn is_email_verified(&mut self, _token: &str) -> Outcome<bool> {
        Ok(false)
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        let name = user.get("name").filter(|v| !v.is_null());
        attribute(match service {
            Service::Facebook => name,
            Service::Instagram => name.or_else(|| user.get("username")),
        })
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        match self.service {
            Service::Facebook => {
                attribute(self.profile(token).await?.get("picture").and_then(|v| v.pointer("/data/url")))
            }
            Service::Instagram => attribute(self.profile(token).await?.get("profile_picture_url")),
        }
    }
}
