//! These providers authenticate the client with HTTP Basic for code exchange
//! and refresh. Each provider has its own form fields and profile format.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Exception, Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, urlencode};

#[derive(Clone, Copy)]
pub(crate) enum Service {
    Autodesk,
    Figma,
    HuggingFace,
    Notion,
    Spotify,
    Zoom,
}

const AUTODESK_TOKEN: &str = "https://developer.api.autodesk.com/authentication/v2/token";
const HUGGING_FACE_TOKEN: &str = "https://huggingface.co/oauth/token";
const NOTION_TOKEN: &str = "https://api.notion.com/v1/oauth/token";
const SPOTIFY_TOKEN: &str = "https://accounts.spotify.com/api/token";
const ZOOM_TOKEN: &str = "https://zoom.us/oauth/token";

pub(crate) struct Adapter {
    service: Service,
    base: OAuth2,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

/// A nullable profile field returned by a PHP method with a string return type.
fn attribute(value: Option<&Json>) -> Outcome<String> {
    match value {
        Some(Json::Array(_) | Json::Object(_)) => {
            Err(Failure::Server(Error::internal("Invalid OAuth2 profile field.")))
        }
        None | Some(Json::Null) => Ok(String::new()),
        Some(value) => Ok(super::text(value)),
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
            Service::Autodesk => &["user-profile:read"],
            Service::HuggingFace => &["openid", "profile", "email"],
            Service::Notion => &[],
            Service::Figma => &["current_user:read"],
            Service::Spotify => &["user-read-email"],
            Service::Zoom => &["user_info:read"],
        };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, tokens: Map::new(), user: Map::new() }
    }

    async fn exchange(&mut self, endpoint: &str, payload: &str) -> Outcome<()> {
        let credentials = format!("{}:{}", self.base.app_id, self.base.app_secret);
        let authorization = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let answer = self.base.request(POST, endpoint, &[("Authorization", &authorization)], payload).await?;
        self.tokens = if matches!(self.service, Service::HuggingFace) {
            super::tokens::parse_tokens(&answer, "Hugging Face")?
        } else {
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?
        };
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let (endpoint, token) = match self.service {
                Service::Autodesk => ("https://developer.api.autodesk.com/userprofile/v1/users/@me", urlencode(token)),
                Service::HuggingFace => ("https://huggingface.co/oauth/userinfo", urlencode(token)),
                Service::Notion => ("https://api.notion.com/v1/users/me", urlencode(token)),
                Service::Figma => ("https://api.figma.com/v1/me", token.to_owned()),
                Service::Spotify => ("https://api.spotify.com/v1/me", urlencode(token)),
                Service::Zoom => ("https://api.zoom.us/v2/users/me", urlencode(token)),
            };
            let bearer = format!("Bearer {token}");
            let mut headers = vec![("Authorization", bearer.as_str())];
            if matches!(self.service, Service::Notion) {
                headers.push(("Notion-Version", "2021-08-16"));
            }
            let answer = self.base.request(GET, endpoint, &headers, "").await?;
            self.user = if matches!(self.service, Service::HuggingFace) {
                assoc(&answer)
                    .filter(|map| map.get("error").is_none_or(Json::is_null))
                    .ok_or_else(|| Exception::new("Hugging Face did not return valid user information.", 400))?
            } else {
                assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 profile.")))?
            };
        }
        Ok(&self.user)
    }
}

fn notion_owner<'a>(user: &'a Map<String, Json>, path: &str) -> Option<&'a Json> {
    user.get("bot").and_then(|bot| bot.pointer("/owner/user")).and_then(|owner| owner.pointer(path))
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
            Service::Autodesk => (
                "https://developer.api.autodesk.com/authentication/v2/authorize",
                query(&[client, scope, state, redirect, response]),
            ),
            Service::HuggingFace => {
                ("https://huggingface.co/oauth/authorize", query(&[client, redirect, response, scope, state]))
            }
            Service::Notion => (
                "https://api.notion.com/v1/oauth/authorize",
                query(&[client, redirect, response, state, ("owner", Some("user"))]),
            ),
            Service::Figma => ("https://www.figma.com/oauth", query(&[response, client, redirect, scope, state])),
            Service::Spotify => {
                ("https://accounts.spotify.com/authorize", query(&[response, client, scope, redirect, state]))
            }
            Service::Zoom => ("https://zoom.us/oauth/authorize", query(&[client, redirect, response, scope, state])),
        };
        format!("{endpoint}?{params}")
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let code = ("code", Some(code));
            let grant = ("grant_type", Some("authorization_code"));
            let redirect = ("redirect_uri", Some(self.base.callback.as_str()));
            let (endpoint, payload) = match self.service {
                Service::Autodesk => (AUTODESK_TOKEN, query(&[redirect, code, grant])),
                Service::HuggingFace => {
                    (HUGGING_FACE_TOKEN, query(&[grant, code, redirect, ("client_id", Some(&self.base.app_id))]))
                }
                Service::Notion => (NOTION_TOKEN, query(&[grant, redirect, code])),
                Service::Figma => ("https://api.figma.com/v1/oauth/token", query(&[redirect, code, grant])),
                Service::Spotify => (SPOTIFY_TOKEN, query(&[code, grant, redirect])),
                Service::Zoom => (ZOOM_TOKEN, query(&[grant, redirect, code])),
            };
            self.exchange(endpoint, &payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let grant = ("grant_type", Some("refresh_token"));
        let refresh = ("refresh_token", Some(refresh_token));
        let (endpoint, payload) = match self.service {
            Service::Autodesk => (AUTODESK_TOKEN, query(&[grant, refresh])),
            Service::HuggingFace => {
                (HUGGING_FACE_TOKEN, query(&[grant, refresh, ("client_id", Some(&self.base.app_id))]))
            }
            Service::Notion => (NOTION_TOKEN, query(&[grant, refresh])),
            Service::Figma => ("https://api.figma.com/v1/oauth/refresh", query(&[refresh])),
            Service::Spotify => (SPOTIFY_TOKEN, query(&[refresh, grant])),
            Service::Zoom => (ZOOM_TOKEN, query(&[grant, refresh])),
        };
        self.exchange(endpoint, &payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        attribute(match service {
            Service::Autodesk => user.get("userId"),
            Service::HuggingFace => user.get("sub"),
            Service::Notion => notion_owner(user, "/id"),
            _ => user.get("id"),
        })
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        attribute(match service {
            Service::Autodesk => user.get("emailId"),
            Service::Notion => notion_owner(user, "/person/email"),
            _ => user.get("email"),
        })
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(match self.service {
            Service::Autodesk => is_true(self.profile(token).await?.get("emailVerified")),
            Service::HuggingFace => is_true(self.profile(token).await?.get("email_verified")),
            // Zoom.php checks for the integer 1 with strict equality.
            Service::Zoom => self.profile(token).await?.get("verified").and_then(Json::as_i64) == Some(1),
            _ => false,
        })
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        attribute(match service {
            Service::Autodesk => user.get("userName"),
            Service::HuggingFace => user.get("name"),
            Service::Notion => notion_owner(user, "/name"),
            Service::Figma => user.get("handle"),
            Service::Spotify => user.get("display_name"),
            Service::Zoom => return Ok(format!("{} {}", field(user, "first_name"), field(user, "last_name"))),
        })
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        let service = self.service;
        let user = self.profile(token).await?;
        attribute(match service {
            Service::Autodesk => [
                "sizeX360", "sizeX240", "sizeX176", "sizeX160", "sizeX120", "sizeX80", "sizeX58", "sizeX50", "sizeX40",
                "sizeX20",
            ]
            .iter()
            .find_map(|key| user.get("profileImages")?.get(*key).filter(|value| !value.is_null())),
            Service::HuggingFace => user.get("picture"),
            Service::Notion => notion_owner(user, "/avatar_url"),
            Service::Figma => user.get("img_url"),
            Service::Spotify => user.get("images").and_then(|images| images.pointer("/0/url")),
            Service::Zoom => user.get("pic_url"),
        })
    }
}
