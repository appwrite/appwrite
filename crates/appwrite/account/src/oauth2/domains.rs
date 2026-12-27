//! Providers using a project-configured domain and a JSON client secret.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, urlencode};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Auth0,
    Authentik,
    Clerk,
    FusionAuth,
    Keycloak,
    Okta,
}

pub(crate) struct Adapter {
    service: Service,
    base: OAuth2,
    endpoint: String,
    prompt: Option<String>,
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
    ) -> Option<Self> {
        // Decline configurations outside the supported form before starting a sign-in.
        let settings = assoc(app_secret)?;
        let (key, path) = match service {
            Service::Auth0 => ("auth0Domain", String::new()),
            Service::Authentik => ("authentikDomain", "/application/o".to_owned()),
            Service::Clerk => ("clerkDomain", "/oauth".to_owned()),
            Service::FusionAuth => ("fusionAuthDomain", "/oauth2".to_owned()),
            Service::Keycloak => {
                let realm = settings.get("keycloakRealm")?.as_str()?;
                if matches!(realm, "" | "0" | "." | "..") {
                    return None;
                }
                let realm = php_std::encoding::rawurlencode(realm.as_bytes());
                ("keycloakDomain", format!("/realms/{realm}/protocol/openid-connect"))
            }
            Service::Okta => {
                let server = match settings.get("authorizationServerId") {
                    Some(Json::Null) | None => "default",
                    Some(value) => value.as_str()?,
                };
                if server.is_empty() || !server.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
                    return None;
                }
                ("oktaDomain", format!("/oauth2/{server}/v1"))
            }
        };
        let prompt = match (service, settings.get("prompt")) {
            (Service::Auth0 | Service::Okta, Some(value)) if !value.is_null() => {
                let parts = value.as_array()?.iter().map(Json::as_str).collect::<Option<Vec<_>>>()?;
                let joined = parts.join(" ");
                (!matches!(joined.as_str(), "" | "0")).then_some(joined)
            }
            _ => None,
        };
        let domain = settings.get(key)?.as_str()?;
        let secret = settings.get("clientSecret")?.as_str()?;
        let (_, suffix) = domain.rsplit_once('.')?;
        if !php_std::filter::validate_domain(domain.as_bytes(), true)
            || !suffix.bytes().any(|b| b.is_ascii_alphabetic())
            || secret.is_empty()
        {
            return None;
        }
        let base =
            OAuth2::new(&["openid", "profile", "email", "offline_access"], app_id, secret, callback, state, scopes);
        Some(Self {
            service,
            base,
            prompt,
            endpoint: format!("https://{domain}{path}"),
            tokens: Map::new(),
            user: Map::new(),
        })
    }

    fn url(&self, action: &str) -> String {
        let action = match (self.service, action) {
            (Service::Keycloak, "authorize") => "auth",
            (Service::Auth0, "token") => "oauth/token",
            _ => action,
        };
        let suffix = if self.service == Service::Authentik { "/" } else { "" };
        format!("{}/{action}{suffix}", self.endpoint)
    }

    async fn exchange(&mut self, payload: &str) -> Outcome<()> {
        let answer = self.base.request(POST, &self.url("token"), &[], payload).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let bearer = format!("Bearer {}", urlencode(token));
            let answer = self.base.request(GET, &self.url("userinfo"), &[("Authorization", &bearer)], "").await?;
            self.user = match assoc(&answer) {
                Some(user) => user,
                // Clerk defaults a null decode to an empty profile, but rejects other scalars.
                None if self.service == Service::Clerk
                    && matches!(serde_json::from_str::<Json>(&answer), Err(_) | Ok(Json::Null)) =>
                {
                    Map::new()
                }
                None => return Err(Failure::Server(Error::internal("Invalid OAuth2 profile."))),
            };
        }
        Ok(&self.user)
    }

    async fn attribute(&mut self, token: &str, key: &str) -> Outcome<String> {
        let user = self.profile(token).await?;
        if matches!(user.get(key), Some(Json::Array(_) | Json::Object(_))) {
            return Err(Failure::Server(Error::internal("Invalid OAuth2 profile field.")));
        }
        Ok(field(user, key))
    }
}

#[async_trait]
impl Provider for Adapter {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let params = query(&[
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("state", Some(&self.base.state_json())),
            ("scope", Some(&self.base.scope())),
            ("response_type", Some("code")),
            ("prompt", self.prompt.as_deref()),
        ]);
        format!("{}?{params}", self.url("authorize"))
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let scope = self.base.scope();
            let payload = query(&[
                ("code", Some(code)),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&self.base.app_secret)),
                ("redirect_uri", Some(&self.base.callback)),
                ("scope", (self.service != Service::Clerk).then_some(scope.as_str())),
                ("grant_type", Some("authorization_code")),
            ]);
            self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let payload = query(&[
            ("refresh_token", Some(refresh_token)),
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&self.base.app_secret)),
            ("grant_type", Some("refresh_token")),
        ]);
        self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, token: &str) -> Outcome<String> {
        self.attribute(token, "sub").await
    }

    async fn user_email(&mut self, token: &str) -> Outcome<String> {
        self.attribute(token, "email").await
    }

    async fn is_email_verified(&mut self, token: &str) -> Outcome<bool> {
        Ok(is_true(self.profile(token).await?.get("email_verified")))
    }

    async fn user_name(&mut self, token: &str) -> Outcome<String> {
        self.attribute(token, "name").await
    }

    async fn user_photo(&mut self, token: &str) -> Outcome<String> {
        if !matches!(self.service, Service::Clerk | Service::Auth0) {
            return Ok(String::new());
        }
        self.attribute(token, "picture").await
    }
}
