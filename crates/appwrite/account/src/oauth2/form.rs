//! Dropbox, Netlify and WordPress exchange a form for tokens and fetch one profile.
//! Keep the field order of each PHP provider when constructing its URLs and forms.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, urlencode};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Dropbox,
    Netlify,
    WordPress,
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
        let defaults: &[&str] = if service == Service::WordPress { &["auth"] } else { &[] };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, payload: &str) -> Outcome<()> {
        let endpoint = match self.service {
            Service::Dropbox => "https://api.dropboxapi.com/oauth2/token",
            Service::Netlify => "https://api.netlify.com/oauth/token",
            Service::WordPress => "https://public-api.wordpress.com/oauth2/token",
        };
        let answer = self.base.request(POST, endpoint, &[], payload).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let (method, endpoint, bearer) = match self.service {
                Service::Dropbox => (POST, "https://api.dropboxapi.com/2/users/get_current_account", urlencode(token)),
                Service::Netlify => (GET, "https://api.netlify.com/api/v1/user", urlencode(token)),
                Service::WordPress => (GET, "https://public-api.wordpress.com/rest/v1/me", token.to_owned()),
            };
            let authorization = format!("Bearer {bearer}");
            let answer = self.base.request(method, endpoint, &[("Authorization", &authorization)], "").await?;
            self.user = match self.service {
                // Netlify.php defaults a null decode to [], but its typed array rejects scalars.
                Service::Netlify => match serde_json::from_str::<Json>(&answer) {
                    Err(_) | Ok(Json::Null) => Map::new(),
                    Ok(Json::Object(map)) => map,
                    Ok(Json::Array(items)) => {
                        items.into_iter().enumerate().map(|(i, value)| (i.to_string(), value)).collect()
                    }
                    Ok(_) => return Err(Failure::Server(Error::internal("Invalid OAuth2 profile."))),
                },
                _ => assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 profile.")))?,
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
        let state = self.base.state_json();
        let state = ("state", Some(state.as_str()));
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
        let response = ("response_type", Some("code"));
        let (endpoint, params) = match self.service {
            Service::Dropbox => {
                ("https://www.dropbox.com/oauth2/authorize", query(&[client, redirect, state, response]))
            }
            Service::Netlify => ("https://app.netlify.com/authorize", query(&[response, client, redirect, state])),
            Service::WordPress => (
                "https://public-api.wordpress.com/oauth2/authorize",
                query(&[client, redirect, response, ("scope", Some(&self.base.scope())), state]),
            ),
        };
        format!("{endpoint}?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let client = ("client_id", Some(self.base.app_id.as_str()));
            let secret = ("client_secret", Some(self.base.app_secret.as_str()));
            let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
            let grant = ("grant_type", Some("authorization_code"));
            let code = ("code", Some(code));
            let payload = match self.service {
                Service::Dropbox => query(&[code, client, secret, redirect, grant]),
                Service::Netlify => query(&[grant, client, secret, redirect, code]),
                Service::WordPress => query(&[client, redirect, secret, grant, code]),
            };
            self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let client = ("client_id", Some(self.base.app_id.as_str()));
        let secret = ("client_secret", Some(self.base.app_secret.as_str()));
        let grant = ("grant_type", Some("refresh_token"));
        let refresh = ("refresh_token", Some(refresh_token));
        let payload = match self.service {
            Service::Dropbox => query(&[refresh, client, secret, grant]),
            Service::Netlify => query(&[grant, client, secret, refresh]),
            Service::WordPress => query(&[client, secret, grant, refresh]),
        };
        self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Dropbox => "account_id",
            Service::Netlify => "id",
            Service::WordPress => "ID",
        };
        Ok(field(self.profile(token).await?, key))
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        // WordPress uses separate fields for displaying the address and asserting verification.
        if service == Service::WordPress && empty(user.get("verified")) {
            return Ok(String::new());
        }
        Ok(field(user, "email"))
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(self.service != Service::Netlify && is_true(self.profile(token).await?.get("email_verified")))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        Ok(match service {
            Service::Dropbox => {
                user.get("name").and_then(Json::as_object).map(|name| field(name, "display_name")).unwrap_or_default()
            }
            Service::Netlify => field(user, "full_name"),
            Service::WordPress => field(user, "username"),
        })
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let key = match self.service {
            Service::Dropbox => "profile_photo_url",
            Service::Netlify => "avatar_url",
            Service::WordPress => "avatar_URL",
        };
        Ok(field(self.profile(token).await?, key))
    }
}
