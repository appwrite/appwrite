//! Providers that carry PKCE in JSON callback state and exchange form-encoded grants.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{
    Exception, Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, is_true, pkce, query, text, urlencode,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Service {
    Appwrite,
    Kick,
    Supabase,
    Vercel,
    Line,
    Linear,
    Railway,
    Roblox,
}

pub(super) struct Adapter {
    service: Service,
    base: OAuth2,
    verifier: Option<String>,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

fn invalid_profile() -> Failure {
    Failure::Server(Error::internal("Invalid OAuth2 profile."))
}

fn attribute(value: Option<&Json>) -> Outcome<String> {
    match value {
        None | Some(Json::Null) => Ok(String::new()),
        Some(Json::Array(_) | Json::Object(_)) => Err(invalid_profile()),
        Some(value) => Ok(text(value)),
    }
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
            Service::Kick => &["user:read"],
            Service::Supabase => &[],
            Service::Appwrite | Service::Line => &["openid", "profile", "email"],
            Service::Linear => &["read"],
            Service::Vercel | Service::Railway => &["openid", "email", "profile", "offline_access"],
            Service::Roblox => &["openid", "profile"],
        };
        let base = OAuth2::new(defaults, app_id, secret, callback, state, scopes);
        Self { service, base, verifier: None, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&self, grant: &str, fields: &[(&str, Option<&str>)]) -> Outcome<Map<String, Json>> {
        let mut params = vec![("grant_type", Some(grant))];
        let mut headers = Vec::new();
        let authorization;
        if matches!(self.service, Service::Railway | Service::Supabase) {
            let pair = format!("{}:{}", self.base.app_id, self.base.app_secret);
            authorization = format!("Basic {}", php_std::encoding::base64_encode(pair.as_bytes()));
            headers.push(("Authorization", authorization.as_str()));
        } else {
            params.push(("client_id", Some(&self.base.app_id)));
            params.push(("client_secret", Some(&self.base.app_secret)));
        }
        params.extend_from_slice(fields);
        self.submit(&headers, &query(&params)).await
    }

    async fn submit(&self, headers: &[(&str, &str)], body: &str) -> Outcome<Map<String, Json>> {
        let url = match self.service {
            Service::Appwrite => "https://cloud.appwrite.io/v1/oauth2/console/token",
            Service::Kick => "https://id.kick.com/oauth/token",
            Service::Supabase => "https://api.supabase.com/v1/oauth/token",
            Service::Vercel => "https://api.vercel.com/login/oauth/token",
            Service::Line => "https://api.line.me/oauth2/v2.1/token",
            Service::Linear => "https://api.linear.app/oauth/token",
            Service::Railway => "https://backboard.railway.com/oauth/token",
            Service::Roblox => "https://apis.roblox.com/oauth/v1/token",
        };
        let response = self.base.request(POST, url, headers, body).await?;
        let tokens = assoc(&response);
        if matches!(self.service, Service::Line | Service::Roblox)
            && empty(tokens.as_ref().and_then(|t| t.get("access_token")))
        {
            return Err(Exception::new(&response, 424).into());
        }
        tokens.ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if !self.user.is_empty() {
            return Ok(&self.user);
        }
        let response = match self.service {
            Service::Line => {
                let id = self.tokens.get("id_token");
                if empty(id) {
                    return Ok(&self.user);
                }
                let params = serde_json::json!({"id_token": id, "client_id": self.base.app_id});
                let body =
                    php_std::encoding::http_build_query(&params, b"", None, php_std::encoding::QueryEncoding::Rfc1738);
                self.base
                    .request(POST, "https://api.line.me/oauth2/v2.1/verify", &[], &String::from_utf8_lossy(&body))
                    .await?
            }
            Service::Linear => {
                let bearer = format!("Bearer {}", urlencode(token));
                self.base
                    .request(
                        POST,
                        "https://api.linear.app/graphql",
                        &[("Authorization", &bearer), ("Content-Type", "application/json")],
                        r#"{"query":"{ viewer { id name email avatarUrl } }"}"#,
                    )
                    .await?
            }
            Service::Kick | Service::Supabase => {
                let url = if self.service == Service::Kick {
                    "https://api.kick.com/public/v1/users"
                } else {
                    "https://api.supabase.com/v1/profile"
                };
                let bearer = format!("Bearer {token}");
                self.base.request(GET, url, &[("Authorization", &bearer)], "").await?
            }
            Service::Appwrite | Service::Vercel | Service::Railway | Service::Roblox => {
                let url = if self.service == Service::Appwrite {
                    "https://cloud.appwrite.io/v1/oauth2/console/userinfo"
                } else if self.service == Service::Vercel {
                    "https://api.vercel.com/login/oauth/userinfo"
                } else if self.service == Service::Railway {
                    "https://backboard.railway.com/oauth/me"
                } else {
                    "https://apis.roblox.com/oauth/v1/userinfo"
                };
                let bearer = format!("Bearer {}", urlencode(token));
                self.base.request(GET, url, &[("Authorization", &bearer)], "").await?
            }
        };
        if self.service == Service::Appwrite {
            self.user = assoc(&response).ok_or_else(invalid_profile)?;
            return Ok(&self.user);
        }
        let mut decoded = serde_json::from_str::<Json>(&response).unwrap_or_default();
        if self.service == Service::Linear {
            decoded = decoded.pointer_mut("/data/viewer").map(Json::take).unwrap_or_default();
        }
        if self.service == Service::Kick {
            decoded = match decoded.get_mut("data") {
                Some(Json::String(value)) if !value.is_empty() => return Err(invalid_profile()),
                Some(data) => data.pointer_mut("/0").map(Json::take).unwrap_or_default(),
                None => Json::Null,
            };
        }
        self.user = match decoded {
            Json::Null => Map::new(),
            Json::Object(map) => map,
            Json::Array(items) => items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
            _ => return Err(invalid_profile()),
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
        let url = match self.service {
            Service::Appwrite => "https://cloud.appwrite.io/v1/oauth2/console/authorize",
            Service::Kick => "https://id.kick.com/oauth/authorize",
            Service::Supabase => "https://api.supabase.com/v1/oauth/authorize",
            Service::Vercel => "https://vercel.com/oauth/authorize",
            Service::Line => "https://access.line.me/oauth2/v2.1/authorize",
            Service::Linear => "https://linear.app/oauth/authorize",
            Service::Railway => "https://backboard.railway.com/oauth/auth",
            Service::Roblox => "https://apis.roblox.com/oauth/v1/authorize",
        };
        let mut state = self.base.state.clone();
        let challenge = pkce::challenge(&mut state, signing_key);
        let state = php_std::json::to_string(&Json::Object(state), php_std::json::Flags::NONE)
            .expect("OAuth state contains JSON values");
        let scopes = if self.service == Service::Linear { self.base.scopes.join(",") } else { self.base.scope() };
        if self.service == Service::Appwrite {
            let params = query(&[
                ("client_id", Some(&self.base.app_id)),
                ("redirect_uri", Some(&self.base.callback)),
                ("state", Some(&state)),
                ("scope", Some(&scopes)),
                ("response_type", Some("code")),
                ("code_challenge", Some(&challenge)),
                ("code_challenge_method", Some("S256")),
            ]);
            return format!("{url}?{params}");
        }
        let params = query(&[
            ("response_type", Some("code")),
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("scope", (self.service != Service::Supabase).then_some(scopes.as_str())),
            ("state", Some(&state)),
            ("code_challenge", Some(&challenge)),
            ("code_challenge_method", Some("S256")),
            ("prompt", (self.service == Service::Railway).then_some("consent")),
        ]);
        format!("{url}?{params}")
    }

    fn parse_state(&mut self, state: &str, signing_keys: &[String]) -> Option<Map<String, Json>> {
        let mut parsed = assoc(state)?;
        self.verifier = pkce::restore(&mut parsed, signing_keys);
        Some(parsed)
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let verifier = self.verifier.get_or_insert_with(pkce::fresh_verifier).clone();
            if self.service == Service::Appwrite {
                let body = query(&[
                    ("code", Some(code)),
                    ("client_id", Some(&self.base.app_id)),
                    ("client_secret", Some(&self.base.app_secret)),
                    ("redirect_uri", Some(&self.base.callback)),
                    ("scope", Some(&self.base.scope())),
                    ("grant_type", Some("authorization_code")),
                    ("code_verifier", Some(&verifier)),
                ]);
                self.tokens = self.submit(&[], &body).await?;
                return Ok(self.tokens.clone());
            }
            let redirect = (self.service != Service::Roblox).then_some(self.base.callback.as_str());
            self.tokens = self
                .exchange(
                    "authorization_code",
                    &[("redirect_uri", redirect), ("code_verifier", Some(&verifier)), ("code", Some(code))],
                )
                .await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh: &str) -> Outcome<Map<String, Json>> {
        self.tokens = if self.service == Service::Appwrite {
            let body = query(&[
                ("refresh_token", Some(refresh)),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&self.base.app_secret)),
                ("grant_type", Some("refresh_token")),
            ]);
            self.submit(&[], &body).await?
        } else {
            self.exchange("refresh_token", &[("refresh_token", Some(refresh))]).await?
        };
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Kick => return Ok(super::field(self.profile(token).await?, "user_id")),
            Service::Supabase => "gotrue_id",
            Service::Linear => "id",
            _ => "sub",
        };
        attribute(self.profile(token).await?.get(key))
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        if self.service == Service::Roblox {
            return Ok(String::new());
        }
        let key = if self.service == Service::Supabase { "primary_email" } else { "email" };
        attribute(self.profile(token).await?.get(key))
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(matches!(self.service, Service::Appwrite | Service::Railway | Service::Vercel)
            && is_true(self.profile(token).await?.get("email_verified")))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        if self.service == Service::Supabase {
            return attribute(self.profile(token).await?.get("username"));
        }
        let roblox = self.service == Service::Roblox;
        let user = self.profile(token).await?;
        if roblox && let Some(nickname) = user.get("nickname").filter(|v| !v.is_null()) {
            return attribute(Some(nickname));
        }
        attribute(user.get("name"))
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Appwrite | Service::Supabase => return Ok(String::new()),
            Service::Kick => "profile_picture",
            Service::Linear => "avatarUrl",
            _ => "picture",
        };
        attribute(self.profile(token).await?.get(key))
    }
}
