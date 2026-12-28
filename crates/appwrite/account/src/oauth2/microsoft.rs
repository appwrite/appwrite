//! Microsoft (`src/Appwrite/Auth/OAuth2/Microsoft.php`). Its secret is always JSON:
//! `{"clientSecret": ..., "tenantID": ..., "prompt": [...]}`.

use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use appwrite_core::Error;

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, empty, field, query, text, urlencode};

pub(crate) struct Microsoft {
    base: OAuth2,
    user: Map<String, Json>,
    tokens: Map<String, Json>,
}

/// `Content-Type: application/x-www-form-urlencoded`, which the token requests name.
const FORM: [(&str, &str); 1] = [("Content-Type", "application/x-www-form-urlencoded")];

impl Microsoft {
    pub(crate) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&["offline_access", "user.read"], app_id, app_secret, callback, state, scopes);
        Self { base, user: Map::new(), tokens: Map::new() }
    }

    /// `getAppSecret()`: the secret's JSON, which must be an array. Anything else is PHP's
    /// `Invalid secret` exception (or `TypeError`), a server error.
    fn app_secret(&self) -> Outcome<Map<String, Json>> {
        match serde_json::from_str::<Json>(&self.base.app_secret) {
            Ok(Json::Object(secret)) => Ok(secret),
            Ok(Json::Array(items)) => Ok(items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()),
            Ok(_) => Err(Failure::Server(Error::internal("The Microsoft secret is not an object."))),
            Err(_) => Err(Failure::Server(Error::internal("Invalid secret"))),
        }
    }

    /// `getClientSecret()`: `$secret['clientSecret'] ?? ''`.
    fn client_secret(&self) -> Outcome<String> {
        Ok(field(&self.app_secret()?, "clientSecret"))
    }

    /// `getTenantID()`: `common` for a provider configured before there was a tenant to name.
    fn tenant(&self) -> Outcome<String> {
        let secret = self.app_secret()?;
        Ok(if empty(secret.get("tenantID")) { "common".to_owned() } else { field(&secret, "tenantID") })
    }

    /// `getPrompt()`: `\implode(' ', $secret['prompt'] ?? [])`.
    fn prompt(&self) -> Outcome<String> {
        Ok(match self.app_secret()?.get("prompt") {
            Some(Json::Array(items)) => items.iter().map(text).collect::<Vec<_>>().join(" "),
            Some(Json::Object(items)) => items.values().map(text).collect::<Vec<_>>().join(" "),
            _ => String::new(),
        })
    }

    /// `\json_decode($answer, true)` into an `array` property: anything else is PHP's `TypeError`.
    fn array(answer: &str) -> Outcome<Map<String, Json>> {
        super::assoc(answer).ok_or_else(|| Failure::Server(Error::internal("Microsoft did not answer JSON.")))
    }

    /// `getUser($accessToken)`: `/v1.0/me` of Microsoft Graph, fetched once, then kept.
    async fn user(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let authorization = format!("Bearer {}", urlencode(access_token));
            let answer = self
                .base
                .request(GET, "https://graph.microsoft.com/v1.0/me", &[("Authorization", authorization.as_str())], "")
                .await?;
            self.user = Self::array(&answer)?;
        }
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Microsoft {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    /// A secret that is no JSON object leaves the tenant and prompt empty here, where PHP fails.
    fn login_url(&self, _signing_key: &str) -> String {
        let tenant = self.tenant().unwrap_or_default();
        let prompt = self.prompt().unwrap_or_default();
        let state = self.base.state_json();
        let scope = self.base.scope();
        format!(
            "https://login.microsoftonline.com/{tenant}/oauth2/v2.0/authorize?{}",
            query(&[
                ("client_id", Some(&self.base.app_id)),
                ("redirect_uri", Some(&self.base.callback)),
                ("state", Some(&state)),
                ("scope", Some(&scope)),
                ("response_type", Some("code")),
                ("response_mode", Some("query")),
                ("prompt", Some(prompt.as_str()).filter(|p| !p.is_empty() && *p != "0")),
            ])
        )
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let url = format!("https://login.microsoftonline.com/{}/oauth2/v2.0/token", self.tenant()?);
            let secret = self.client_secret()?;
            let scope = self.base.scope();
            let payload = query(&[
                ("code", Some(code)),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&secret)),
                ("redirect_uri", Some(&self.base.callback)),
                ("scope", Some(&scope)),
                ("grant_type", Some("authorization_code")),
            ]);
            let answer = self.base.request(POST, &url, &FORM, &payload).await?;
            self.tokens = Self::array(&answer)?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let url = format!("https://login.microsoftonline.com/{}/oauth2/v2.0/token", self.tenant()?);
        let secret = self.client_secret()?;
        let payload = query(&[
            ("refresh_token", Some(refresh_token)),
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&secret)),
            ("grant_type", Some("refresh_token")),
        ]);
        let answer = self.base.request(POST, &url, &FORM, &payload).await?;
        self.tokens = Self::array(&answer)?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "id"))
    }

    async fn user_email(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "userPrincipalName"))
    }

    /// Graph's `/me` verifies no address, so none is taken as verified.
    async fn is_email_verified(&mut self, _access_token: &str) -> Outcome<bool> {
        Ok(false)
    }

    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "displayName"))
    }

    async fn user_photo(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_url_names_the_tenant() {
        let secret = r#"{"clientSecret":"cs","tenantID":"common"}"#;
        let microsoft = Microsoft::new("app", secret, "https://cb", Map::new(), &[]);
        let url = microsoft.login_url("test");
        assert!(url.starts_with(
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=app&redirect_uri=https%3A%2F%2Fcb&state="
        ));
        assert!(url.ends_with("&scope=offline_access+user.read&response_type=code&response_mode=query"), "{url}");
        assert_eq!(microsoft.client_secret().unwrap(), "cs");
        let prompted = Microsoft::new("app", r#"{"tenantID":"t","prompt":["login"]}"#, "", Map::new(), &[]);
        assert!(prompted.login_url("test").ends_with("&prompt=login"));
        assert_eq!(prompted.client_secret().unwrap(), "");
        assert!(matches!(Microsoft::new("", "plain", "", Map::new(), &[]).tenant(), Err(Failure::Server(_))));
    }
}
