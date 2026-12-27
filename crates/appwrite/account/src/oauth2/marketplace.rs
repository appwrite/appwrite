//! Cloudflare, Etsy and VK sign-ins.

use super::{
    Exception, Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, pkce, query, text, tokens, urlencode,
};
use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Service {
    Cloudflare,
    Etsy,
    Vk,
}

pub(super) struct Adapter {
    service: Service,
    base: OAuth2,
    verifier: Option<String>,
    encoded_state: String,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

fn invalid_profile() -> Failure {
    Failure::Server(Error::internal("Invalid OAuth2 profile."))
}

fn attribute(value: Option<&Json>, required: bool) -> Outcome<String> {
    match value {
        Some(Json::Array(_) | Json::Object(_)) => Err(invalid_profile()),
        None | Some(Json::Null) if required => Err(invalid_profile()),
        None | Some(Json::Null) => Ok(String::new()),
        Some(value) => Ok(text(value)),
    }
}

fn etsy_id(token: &str) -> &str {
    token.split_once('.').map_or(token, |(id, _)| id)
}

impl Adapter {
    pub(super) fn new(
        service: Service,
        app_id: &str,
        secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let defaults: &[&str] = match service {
            Service::Cloudflare => &["user-details.read", "offline_access"],
            Service::Etsy => &["email_r", "profile_r"],
            Service::Vk => &["vkid.personal_info", "email"],
        };
        let base = OAuth2::new(defaults, app_id, secret, callback, state, scopes);
        Self { service, base, verifier: None, encoded_state: String::new(), tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&self, body: &str, device: &str) -> Outcome<Map<String, Json>> {
        let (url, headers): (_, &[(&str, &str)]) = match self.service {
            Service::Cloudflare => ("https://dash.cloudflare.com/oauth2/token", &[("Accept", "application/json")]),
            Service::Etsy => ("https://api.etsy.com/v3/public/oauth/token", &[]),
            Service::Vk => ("https://id.vk.ru/oauth2/auth", &[]),
        };
        let response = self.base.request(POST, url, headers, body).await?;
        match self.service {
            Service::Cloudflare => tokens::parse_tokens(&response, "Cloudflare"),
            Service::Etsy => {
                assoc(&response).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))
            }
            Service::Vk => {
                let mut tokens = assoc(&response).unwrap_or_default();
                if empty(tokens.get("access_token")) {
                    return Err(Exception::new(&response, 424).into());
                }
                if !empty(tokens.get("refresh_token")) {
                    let token = field(&tokens, "refresh_token");
                    tokens.insert("refresh_token".into(), Json::String(format!("{device}:{token}")));
                }
                Ok(tokens)
            }
        }
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if !self.user.is_empty() {
            return Ok(&self.user);
        }
        self.user = match self.service {
            Service::Cloudflare => {
                let auth = format!("Bearer {}", urlencode(token));
                let response = self
                    .base
                    .request(
                        GET,
                        "https://api.cloudflare.com/client/v4/user",
                        &[("Authorization", &auth), ("Accept", "application/json")],
                        "",
                    )
                    .await?;
                let mut decoded = assoc(&response).unwrap_or_default();
                match decoded.remove("result").filter(|_| !empty(decoded.get("success"))) {
                    Some(Json::Object(user)) => user,
                    Some(Json::Array(items)) => {
                        items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()
                    }
                    _ => return Err(Exception::new("Cloudflare did not return valid user information.", 400).into()),
                }
            }
            Service::Etsy => {
                let url = format!("https://api.etsy.com/v3/application/users/{}", etsy_id(token));
                let auth = format!("Bearer {token}");
                let key = format!("{}:{}", self.base.app_id, self.base.app_secret);
                let response =
                    self.base.request(GET, &url, &[("Authorization", &auth), ("x-api-key", &key)], "").await?;
                assoc(&response).ok_or_else(invalid_profile)?
            }
            Service::Vk => {
                let body = query(&[("client_id", Some(&self.base.app_id)), ("access_token", Some(token))]);
                let response = self.base.request(POST, "https://id.vk.ru/oauth2/user_info", &[], &body).await?;
                match assoc(&response).and_then(|mut data| data.remove("user")) {
                    None | Some(Json::Null) => Map::new(),
                    Some(Json::Object(user)) => user,
                    Some(Json::Array(items)) => {
                        items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()
                    }
                    _ => return Err(invalid_profile()),
                }
            }
        };
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Adapter {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, signing_key: &str) -> String {
        let mut state = self.base.state.clone();
        let challenge = pkce::challenge(&mut state, signing_key);
        let state = if self.service == Service::Vk {
            pkce::encode_state(state)
        } else {
            php_std::json::to_string(&Json::Object(state), php_std::json::Flags::NONE)
                .expect("OAuth state contains JSON values")
        };
        let scope = self.base.scope();
        let response = ("response_type", Some("code"));
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let scopes = ("scope", Some(scope.as_str()));
        let state = ("state", Some(state.as_str()));
        let (url, mut params) = match self.service {
            Service::Cloudflare => {
                ("https://dash.cloudflare.com/oauth2/auth", vec![client, redirect, response, scopes, state])
            }
            Service::Etsy => ("https://www.etsy.com/oauth/connect", vec![client, redirect, response, state, scopes]),
            Service::Vk => ("https://id.vk.ru/authorize", vec![response, client, redirect, scopes, state]),
        };
        params.push(("code_challenge", Some(&challenge)));
        params.push(("code_challenge_method", Some("S256")));
        format!("{url}?{}", query(&params))
    }

    fn parse_state(&mut self, state: &str, keys: &[String]) -> Option<Map<String, Json>> {
        let mut parsed = if self.service == Service::Vk {
            let raw = state.replace('-', "+").replace('_', "/");
            let bytes = php_std::encoding::base64_decode(raw.as_bytes(), false)?;
            let map = assoc(std::str::from_utf8(&bytes).ok()?)?;
            self.encoded_state = state.to_owned();
            map
        } else {
            assoc(state)?
        };
        self.verifier = pkce::restore(&mut parsed, keys);
        Some(parsed)
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let grant = ("grant_type", Some("authorization_code"));
            let client = ("client_id", Some(self.base.app_id.as_str()));
            let secret = ("client_secret", Some(self.base.app_secret.as_str()));
            let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
            let verifier = ("code_verifier", Some(self.verifier.get_or_insert_with(pkce::fresh_verifier).as_str()));
            let code = ("code", Some(code));
            let body = match self.service {
                Service::Cloudflare => query(&[grant, code, redirect, client, secret, verifier]),
                Service::Etsy => query(&[grant, client, redirect, code, verifier]),
                Service::Vk => query(&[
                    grant,
                    client,
                    secret,
                    redirect,
                    verifier,
                    ("device_id", Some(&self.base.device_id)),
                    ("state", Some(&self.encoded_state)),
                    code,
                ]),
            };
            self.tokens = self.exchange(&body, &self.base.device_id).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        let grant = ("grant_type", Some("refresh_token"));
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let secret = ("client_secret", Some(self.base.app_secret.as_str()));
        let token = ("refresh_token", Some(refresh));
        let (device, body) = match self.service {
            Service::Cloudflare => ("", query(&[grant, token, client, secret])),
            Service::Etsy => ("", query(&[grant, client, token])),
            Service::Vk => {
                let (device, value) = refresh.split_once(':').unwrap_or((refresh, ""));
                let state = hex::encode(utopia_auth::random_bytes(16));
                (
                    device,
                    query(&[
                        grant,
                        client,
                        secret,
                        ("device_id", Some(device)),
                        ("state", Some(&state)),
                        ("refresh_token", Some(value)),
                    ]),
                )
            }
        };
        self.tokens = self.exchange(&body, device).await?;
        if self.service != Service::Vk && empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        if self.service == Service::Etsy {
            return Ok(etsy_id(token).to_owned());
        }
        let key = if self.service == Service::Vk { "user_id" } else { "id" };
        Ok(field(self.profile(token).await?, key))
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        match service {
            Service::Cloudflare => Ok(field(user, "email")),
            Service::Etsy => attribute(user.get("primary_email"), true),
            Service::Vk => attribute(user.get("email"), false),
        }
    }

    async fn is_email_verified(&mut self, _token: &str) -> Outcome<bool> {
        Ok(false)
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let etsy = self.service == Service::Etsy;
        let user = self.profile(token).await?;
        if etsy {
            return attribute(user.get("login_name"), true);
        }
        let name = format!("{} {}", field(user, "first_name"), field(user, "last_name"));
        Ok(name.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b']).to_owned())
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Cloudflare => return Ok(String::new()),
            Service::Etsy => "image_url_75x75",
            Service::Vk => "avatar",
        };
        attribute(self.profile(token).await?.get(key), false)
    }
}
