//! Providers using configured HTTPS endpoints and a JSON client secret.

use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};
use utopia_client::Uri;

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, is_true, query, urlencode};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    Auth0,
    Authentik,
    Clerk,
    FusionAuth,
    Keycloak,
    Oidc,
    Okta,
}

struct Endpoints {
    authorize: String,
    token: String,
    userinfo: String,
}

fn hostname(domain: &str) -> bool {
    domain.rsplit_once('.').is_some_and(|(_, suffix)| suffix.bytes().any(|b| b.is_ascii_alphabetic()))
        && php_std::filter::validate_domain(domain.as_bytes(), true)
}

// Only accept explicit HTTPS endpoints here. Discovery stays on PHP for the entire flow.
fn explicit_endpoint(value: &Json) -> Option<String> {
    let url = value.as_str()?;
    let uri = url.parse::<Uri>().ok()?;
    if uri.scheme_str()? != "https"
        || uri.authority()?.as_str() != uri.host()?
        || !hostname(uri.host()?)
        || uri.query().is_some()
        || url.contains(['#', '\\'])
    {
        return None;
    }
    Some(url.to_owned())
}

pub(crate) struct Adapter {
    service: Service,
    base: OAuth2,
    endpoints: Endpoints,
    max_age: Option<String>,
    prompt: Option<String>,
    tokens: Map<String, Json>,
    user: Map<String, Json>,
}

impl Endpoints {
    fn new(service: Service, settings: &Map<String, Json>) -> Option<Self> {
        let (key, path) = match service {
            Service::Oidc => {
                let profile = match settings.get("userInfoEndpoint") {
                    None | Some(Json::Null) => settings.get("userinfoEndpoint")?,
                    Some(value) => value,
                };
                return Some(Self {
                    authorize: explicit_endpoint(settings.get("authorizationEndpoint")?)?,
                    token: explicit_endpoint(settings.get("tokenEndpoint")?)?,
                    userinfo: explicit_endpoint(profile)?,
                });
            }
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
        let domain = settings.get(key)?.as_str()?;
        if !hostname(domain) {
            return None;
        }
        let base = format!("https://{domain}{path}");
        let suffix = if service == Service::Authentik { "/" } else { "" };
        let authorize = if service == Service::Keycloak { "auth" } else { "authorize" };
        let token = if service == Service::Auth0 { "oauth/token" } else { "token" };
        Some(Self {
            authorize: format!("{base}/{authorize}{suffix}"),
            token: format!("{base}/{token}{suffix}"),
            userinfo: format!("{base}/userinfo{suffix}"),
        })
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
    ) -> Option<Self> {
        // Decline configurations outside the supported form before starting a sign-in.
        let settings = assoc(app_secret)?;
        let endpoints = Endpoints::new(service, &settings)?;
        let secret = settings.get("clientSecret")?.as_str()?;
        if secret.is_empty() {
            return None;
        }
        let prompt = match (service, settings.get("prompt")) {
            (Service::Oidc, Some(Json::String(value))) => (!matches!(value.as_str(), "" | "0")).then(|| value.clone()),
            (Service::Auth0 | Service::Okta | Service::Oidc, Some(value)) if !value.is_null() => {
                let parts = value.as_array()?.iter().map(Json::as_str).collect::<Option<Vec<_>>>()?;
                let joined = parts.join(" ");
                (!matches!(joined.as_str(), "" | "0")).then_some(joined)
            }
            _ => None,
        };
        let max_age = match (service, settings.get("maxAge")) {
            (Service::Oidc, Some(Json::String(value))) if value.is_empty() => None,
            (Service::Oidc, Some(Json::String(value))) => {
                Some(php_std::format::str_to_int(value.as_bytes()).to_string())
            }
            (Service::Oidc, Some(Json::Number(value))) => Some(value.as_i64()?.to_string()),
            (Service::Oidc, Some(value)) if !value.is_null() => return None,
            _ => None,
        };
        let defaults: &[&str] = if service == Service::Oidc {
            &["openid", "profile", "email"]
        } else {
            &["openid", "profile", "email", "offline_access"]
        };
        let base = OAuth2::new(defaults, app_id, secret, callback, state, scopes);
        Some(Self { service, base, endpoints, prompt, max_age, tokens: Map::new(), user: Map::new() })
    }

    async fn exchange(&mut self, payload: &str) -> Outcome<()> {
        let answer = self.base.request(POST, &self.endpoints.token, &[], payload).await?;
        self.tokens =
            assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("Invalid OAuth2 token response.")))?;
        Ok(())
    }

    async fn profile(&mut self, token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let bearer = format!("Bearer {}", urlencode(token));
            let answer = self.base.request(GET, &self.endpoints.userinfo, &[("Authorization", &bearer)], "").await?;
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
            ("max_age", self.max_age.as_deref()),
        ]);
        format!("{}?{params}", self.endpoints.authorize)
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
