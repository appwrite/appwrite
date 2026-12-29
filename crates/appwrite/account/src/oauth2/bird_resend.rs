//! Bird and Resend share the same PKCE form exchange and JSON state. Bird links a user, or
//! the workspace when it names no user, to an existing account. Resend identifies the grant by
//! its subject.
use super::{Failure, GET, OAuth2, Outcome, POST, Provider, assoc, empty, field, pkce, query};
use appwrite_core::Error;
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

#[derive(Clone, Copy)]
pub(super) enum Service {
    Bird,
    Resend,
}

impl Service {
    fn endpoint(self) -> &'static str {
        match self {
            Self::Bird => "https://platform.bird.com/v1/oauth",
            Self::Resend => "https://api.resend.com/oauth",
        }
    }
}

pub(super) struct Adapter {
    service: Service,
    base: OAuth2,
    verifier: Option<String>,
    tokens: Map<String, Json>,
    workspace: Map<String, Json>,
}

impl Adapter {
    pub(super) fn new(
        service: Service,
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let defaults: &[&str] = match service {
            Service::Bird => &["workspace:read"],
            Service::Resend => &[],
        };
        let base = OAuth2::new(defaults, app_id, app_secret, callback, state, scopes);
        Self { service, base, verifier: None, tokens: Map::new(), workspace: Map::new() }
    }

    async fn exchange(&self, payload: &str) -> Outcome<Map<String, Json>> {
        let url = format!("{}/token", self.service.endpoint());
        let answer = self.base.request(POST, &url, &[], payload).await?;
        assoc(&answer).ok_or_else(|| Failure::Server(Error::internal("The OAuth2 provider did not answer JSON.")))
    }

    async fn workspace(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.workspace.is_empty() {
            let bearer = format!("Bearer {access_token}");
            let headers = [("Authorization", bearer.as_str())];
            self.workspace = match self.base.request(GET, "https://platform.bird.com/v1/workspace", &headers, "").await
            {
                Ok(answer) => assoc(&answer).unwrap_or_default(),
                Err(Failure::Provider(_)) => Map::new(),
                Err(error) => return Err(error),
            };
        }
        Ok(&self.workspace)
    }
}

/// The user in Bird's `/v1/auth/me` answer, `None` when Bird names none or refuses the token: the
/// workspace is the identity then. An outage is not a refusal: falling back on it would link the
/// workspace for someone who has a user ID. A request that never reached Bird has an empty answer,
/// and an empty ID.
fn bird_user(answer: Outcome<String>) -> Outcome<Option<String>> {
    match answer {
        Ok(answer) if answer.is_empty() => Ok(Some(String::new())),
        Ok(answer) => Ok(assoc(&answer).filter(|user| !empty(user.get("id"))).map(|user| field(&user, "id"))),
        Err(Failure::Provider(refusal)) if refusal.code < 500 && refusal.code != 429 => Ok(None),
        Err(error) => Err(error),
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
        let state = php_std::json::to_string(&Json::Object(state), php_std::json::Flags::NONE)
            .expect("OAuth state contains JSON values");
        let params = query(&[
            ("response_type", Some("code")),
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("scope", Some(&self.base.scope())),
            ("state", Some(&state)),
            ("code_challenge", Some(&challenge)),
            ("code_challenge_method", Some("S256")),
        ]);
        format!("{}/authorize?{params}", self.service.endpoint())
    }

    fn parse_state(&mut self, state: &str, signing_keys: &[String]) -> Option<Map<String, Json>> {
        let mut parsed = assoc(state)?;
        self.verifier = pkce::restore(&mut parsed, signing_keys);
        Some(parsed)
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let verifier = self.verifier.get_or_insert_with(pkce::fresh_verifier);
            let payload = query(&[
                ("grant_type", Some("authorization_code")),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&self.base.app_secret)),
                ("code", Some(code)),
                ("redirect_uri", Some(&self.base.callback)),
                ("code_verifier", Some(verifier)),
            ]);
            self.tokens = self.exchange(&payload).await?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let payload = query(&[
            ("grant_type", Some("refresh_token")),
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&self.base.app_secret)),
            ("refresh_token", Some(refresh_token)),
        ]);
        self.tokens = self.exchange(&payload).await?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    fn is_link_only(&self) -> bool {
        matches!(self.service, Service::Bird)
    }

    async fn user_id(&mut self, access_token: &str) -> Outcome<String> {
        match self.service {
            Service::Bird => {
                let bearer = format!("Bearer {access_token}");
                let headers = [("Authorization", bearer.as_str())];
                let answer = self.base.request(GET, "https://platform.bird.com/v1/auth/me", &headers, "").await;
                if let Some(id) = bird_user(answer)? {
                    return Ok(id);
                }
                if self.tokens.get("workspace_id").is_some_and(|id| !id.is_null()) {
                    return Ok(field(&self.tokens, "workspace_id"));
                }
                Ok(field(self.workspace(access_token).await?, "id"))
            }
            Service::Resend => {
                let claims = access_token
                    .split('.')
                    .nth(1)
                    .and_then(pkce::decode)
                    .and_then(|bytes| serde_json::from_slice::<Map<String, Json>>(&bytes).ok());
                Ok(claims.map(|claims| field(&claims, "sub")).unwrap_or_default())
            }
        }
    }

    async fn user_email(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(String::new())
    }
    async fn is_email_verified(&mut self, _access_token: &str) -> Outcome<bool> {
        Ok(false)
    }
    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        match self.service {
            Service::Bird => Ok(field(self.workspace(access_token).await?, "name")),
            Service::Resend => Ok(String::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Exception;
    use super::*;

    #[test]
    fn bird_names_the_user_unless_it_refuses_the_token() {
        let user = |answer: &str| bird_user(Ok(answer.to_owned())).ok().flatten();
        assert_eq!(user(r#"{"id":"usr_1"}"#).as_deref(), Some("usr_1"));
        assert_eq!(user(r#"{"id":null}"#), None);
        assert_eq!(user("{}"), None);
        assert_eq!(user("").as_deref(), Some(""));

        let refused = |status| bird_user(Err(Exception::new("{}", status).into()));
        assert!(matches!(refused(401), Ok(None)));
        assert!(matches!(refused(403), Ok(None)));
        assert!(matches!(refused(429), Err(Failure::Provider(_))));
        assert!(matches!(refused(503), Err(Failure::Provider(_))));
    }
}
