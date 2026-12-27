//! ChatGPT.php. Sign-in requires a verified ID token bound to the browser's nonce.
use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use super::{Exception, OAuth2, Outcome, POST, Provider, empty, is_true, oidc::Identity, pkce, query};

const AUTHORIZE: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";

pub(super) struct ChatGpt {
    base: OAuth2,
    identity: Identity,
    verifier: Option<String>,
    nonce: Option<String>,
    tokens: Map<String, Json>,
    claims: Map<String, Json>,
}

impl ChatGpt {
    pub(super) fn new(app_id: &str, secret: &str, callback: &str, state: Map<String, Json>, scopes: &[String]) -> Self {
        Self {
            base: OAuth2::new(&["openid", "profile", "email"], app_id, secret, callback, state, scopes),
            identity: Identity::new("https://auth.openai.com", "https://auth.openai.com/.well-known/jwks.json"),
            verifier: None,
            nonce: None,
            tokens: Map::new(),
            claims: Map::new(),
        }
    }

    async fn exchange(&mut self, payload: &str, refresh: bool) -> Outcome<()> {
        let credentials = format!("{}:{}", self.base.app_id, self.base.app_secret);
        let auth = format!("Basic {}", php_std::encoding::base64_encode(credentials.as_bytes()));
        let answer = self.base.request(POST, TOKEN, &[("Authorization", &auth)], payload).await?;
        let tokens = super::assoc(&answer).unwrap_or_default();
        let claims = if refresh && empty(tokens.get("id_token")) {
            Map::new()
        } else {
            let id_token = tokens
                .get("id_token")
                .and_then(Json::as_str)
                .filter(|token| !token.is_empty())
                .ok_or_else(|| Exception::new("OpenAI did not return an ID token.", 400))?;
            let nonce = if refresh { None } else { self.nonce.as_deref() };
            self.identity.verify(id_token, &self.base.app_id, nonce, !refresh).await?
        };
        self.tokens = tokens;
        self.claims = claims;
        Ok(())
    }

    fn claim(&self, name: &str) -> &str {
        self.claims.get(name).and_then(Json::as_str).unwrap_or_default()
    }
}

#[async_trait]
impl Provider for ChatGpt {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, signing_key: &str) -> String {
        let mut state = self.base.state.clone();
        let challenge = pkce::challenge(&mut state, signing_key);
        let nonce = pkce::encode(&utopia_auth::random_bytes(32));
        state.insert("_nonce".into(), pkce::seal(&nonce, signing_key));
        let state = php_std::json::to_string(&Json::Object(state), php_std::json::Flags::NONE)
            .expect("OAuth state contains JSON values");
        let params = query(&[
            ("response_type", Some("code")),
            ("client_id", Some(&self.base.app_id)),
            ("redirect_uri", Some(&self.base.callback)),
            ("scope", Some(&self.base.scope())),
            ("state", Some(&state)),
            ("nonce", Some(&nonce)),
            ("code_challenge", Some(&challenge)),
            ("code_challenge_method", Some("S256")),
        ]);
        format!("{AUTHORIZE}?{params}")
    }
    fn parse_state(&mut self, state: &str, signing_keys: &[String]) -> Option<Map<String, Json>> {
        let mut state = super::assoc(state)?;
        self.verifier = pkce::restore(&mut state, signing_keys);
        self.nonce = state.remove("_nonce").and_then(|envelope| pkce::open(&envelope, signing_keys));
        Some(state)
    }
    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let verifier = self.verifier.get_or_insert_with(pkce::fresh_verifier);
            let payload = query(&[
                ("grant_type", Some("authorization_code")),
                ("code", Some(code)),
                ("redirect_uri", Some(&self.base.callback)),
                ("code_verifier", Some(verifier)),
            ]);
            self.exchange(&payload, false).await?;
        }
        Ok(self.tokens.clone())
    }
    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        if !refresh_token.is_empty() {
            let payload = query(&[("grant_type", Some("refresh_token")), ("refresh_token", Some(refresh_token))]);
            self.exchange(&payload, true).await?;
            if empty(self.tokens.get("refresh_token")) {
                self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
            }
        }
        Ok(self.tokens.clone())
    }
    async fn user_id(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(self.claim("sub").to_owned())
    }
    async fn user_email(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(self.claim("email").to_owned())
    }
    async fn is_email_verified(&mut self, _access_token: &str) -> Outcome<bool> {
        Ok(!self.claim("email").is_empty() && is_true(self.claims.get("email_verified")))
    }
    async fn user_name(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(self.claim("name").to_owned())
    }
    async fn user_photo(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(self.claim("picture").to_owned())
    }
}
