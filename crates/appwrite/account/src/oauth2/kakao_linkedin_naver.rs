//! Kakao, LinkedIn and Naver sign-in. Naver sends the callback state verbatim in its token form.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{
    Exception, Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, text, urlencode,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Kakao,
    LinkedIn,
    Naver,
}

pub(crate) struct Adapter {
    service: Service,
    base: OAuth2,
    returned_state: String,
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
        let defaults: &[&str] = if service == Service::LinkedIn { &["openid", "profile", "email"] } else { &[] };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, returned_state: String::new(), tokens: Map::new(), user: Map::new() }
    }

    fn kakao_prompt(&self) -> String {
        match self.base.app_secret_object().get("prompt") {
            Some(Json::Array(items)) => items.iter().map(text).collect::<Vec<_>>().join(","),
            Some(Json::Object(items)) => items.values().map(text).collect::<Vec<_>>().join(","),
            _ => String::new(),
        }
    }

    async fn exchange(&mut self, payload: &str) -> Outcome<()> {
        let (endpoint, headers): (_, &[(&str, &str)]) = match self.service {
            Service::Kakao => (
                "https://kauth.kakao.com/oauth/token",
                &[("Content-Type", "application/x-www-form-urlencoded;charset=utf-8")],
            ),
            Service::LinkedIn => ("https://www.linkedin.com/oauth/v2/accessToken", &[]),
            Service::Naver => ("https://nid.naver.com/oauth2.0/token", &[]),
        };
        let answer = self.base.request(POST, endpoint, headers, payload).await?;
        self.tokens = if self.service == Service::Naver {
            assoc(&answer)
                .filter(|map| map.get("error").is_none_or(Json::is_null))
                .ok_or_else(|| Exception::new(&answer, 400))?
        } else {
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?
        };
        Ok(())
    }

    fn token_form(&self, refresh: bool, value: &str) -> String {
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let secret =
            if self.service == Service::Kakao { self.base.client_secret() } else { self.base.app_secret.clone() };
        let secret = ("client_secret", Some(secret.as_str()));
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let grant = ("grant_type", Some(if refresh { "refresh_token" } else { "authorization_code" }));
        let input = (if refresh { "refresh_token" } else { "code" }, Some(value));
        match self.service {
            Service::LinkedIn => query(&[grant, input, redirect, client, secret]),
            _ if refresh => query(&[grant, client, secret, input]),
            Service::Kakao => query(&[grant, client, secret, redirect, input]),
            Service::Naver => query(&[grant, client, secret, input, ("state", Some(&self.returned_state))]),
        }
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let (endpoint, token) = match self.service {
                Service::Kakao => ("https://kapi.kakao.com/v2/user/me", token.to_owned()),
                Service::LinkedIn => ("https://api.linkedin.com/v2/userinfo", urlencode(token)),
                Service::Naver => ("https://openapi.naver.com/v1/nid/me", token.to_owned()),
            };
            let bearer = format!("Bearer {token}");
            let answer = self.base.request(GET, endpoint, &[("Authorization", &bearer)], "").await?;
            self.user = match self.service {
                Service::Kakao => assoc(&answer).unwrap_or_default(),
                Service::LinkedIn => {
                    assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 profile.")))?
                }
                Service::Naver => match assoc(&answer).and_then(|mut data| data.remove("response")) {
                    Some(Json::Object(profile)) => profile,
                    Some(Json::Array(items)) => {
                        items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()
                    }
                    _ => return Err(Exception::new("Naver did not return valid user information.", 400).into()),
                },
            };
        }
        Ok(&self.user)
    }
}

fn kakao_value(profile: &Map<String, Json>, path: &str) -> String {
    profile.get("kakao_account").and_then(|account| account.pointer(path)).map(text).unwrap_or_default()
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
            Service::Kakao => {
                let prompt = self.kakao_prompt();
                let scopes = self.base.scopes.join(",");
                (
                    "https://kauth.kakao.com/oauth/authorize",
                    query(&[
                        client,
                        redirect,
                        response,
                        state,
                        ("prompt", Some(prompt.as_str()).filter(|p| !p.is_empty() && *p != "0")),
                        ("scope", (!self.base.scopes.is_empty()).then_some(scopes.as_str())),
                    ]),
                )
            }
            Service::LinkedIn => (
                "https://www.linkedin.com/oauth/v2/authorization",
                query(&[response, client, redirect, ("scope", Some(&self.base.scope())), state]),
            ),
            Service::Naver => ("https://nid.naver.com/oauth2.0/authorize", query(&[response, client, redirect, state])),
        };
        format!("{endpoint}?{params}")
    }

    fn parse_state(&mut self, state: &str, _signing_keys: &[String]) -> Option<Map<String, Json>> {
        if self.service == Service::Naver {
            state.clone_into(&mut self.returned_state);
        }
        assoc(state)
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            self.exchange(&self.token_form(false, code)).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        self.exchange(&self.token_form(true, refresh)).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let key = if self.service == Service::LinkedIn { "sub" } else { "id" };
        Ok(field(self.profile(token).await?, key))
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        Ok(if service == Service::Kakao { kakao_value(user, "/email") } else { field(user, "email") })
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(match self.service {
            Service::Naver => false,
            Service::LinkedIn => is_true(self.profile(token).await?.get("email_verified")),
            Service::Kakao => self.profile(token).await?.get("kakao_account").is_some_and(|account| {
                !empty(account.get("email"))
                    && is_true(account.get("is_email_verified"))
                    && is_true(account.get("is_email_valid"))
            }),
        })
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        Ok(match service {
            Service::Kakao => kakao_value(user, "/profile/nickname"),
            _ if user.get("name").is_some_and(|value| !value.is_null()) => field(user, "name"),
            Service::Naver => field(user, "nickname"),
            Service::LinkedIn => {
                let first = field(user, "given_name");
                match user.get("family_name").filter(|value| !value.is_null()) {
                    None => first,
                    Some(last) if empty(user.get("given_name")) => text(last),
                    Some(last) => format!("{first} {}", text(last)),
                }
            }
        })
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        Ok(match service {
            Service::Kakao => kakao_value(user, "/profile/profile_image_url"),
            Service::LinkedIn => field(user, "picture"),
            Service::Naver => field(user, "profile_image"),
        })
    }
}
