//! The mock providers the e2e suites sign in with: `Mock.php`, and its subclasses
//! `MockUnverified.php`, `MockNoEmail.php` and `MockLinkOnly.php`. They talk to the Mock module's
//! routes on `http://localhost`, the process's own port 80 ([`crate::mock`]).

use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use appwrite_core::Error;

use super::{Failure, GET, OAuth2, Outcome, Provider, empty, field, query, urlencode};

/// `$version`.
const VERSION: &str = "v1";

/// Which mock class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Variant {
    /// `Mock`.
    Mock,
    /// `MockUnverified`: its user's address is not verified.
    Unverified,
    /// `MockNoEmail`: its user has no address.
    NoEmail,
    /// `MockLinkOnly` (a `MockNoEmail`): its identity may only be linked.
    LinkOnly,
}

pub(crate) struct Mock {
    base: OAuth2,
    variant: Variant,
    user: Map<String, Json>,
    tokens: Map<String, Json>,
}

impl Mock {
    pub(crate) fn new(
        variant: Variant,
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&["email"], app_id, app_secret, callback, state, scopes);
        Self { base, variant, user: Map::new(), tokens: Map::new() }
    }

    /// `\json_decode($answer, true)` into an `array` property: anything else is PHP's `TypeError`.
    fn array(answer: &str) -> Outcome<Map<String, Json>> {
        super::assoc(answer).ok_or_else(|| Failure::Server(Error::internal("The mock provider did not answer JSON.")))
    }

    /// `getUser($accessToken)`: fetched once, then kept.
    async fn user(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let path = match self.variant {
                Variant::Mock => "user",
                Variant::Unverified => "user-unverified",
                Variant::NoEmail | Variant::LinkOnly => "user-no-email",
            };
            let url = format!(
                "http://localhost/{VERSION}/mock/tests/general/oauth2/{path}?token={}",
                urlencode(access_token)
            );
            let answer = self.base.request(GET, &url, &[], "").await?;
            self.user = Self::array(&answer)?;
        }
        Ok(&self.user)
    }
}

#[async_trait]
impl Provider for Mock {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let state = self.base.state_json();
        let scope = self.base.scope();
        format!(
            "http://localhost/{VERSION}/mock/tests/general/oauth2?{}",
            query(&[
                ("client_id", Some(&self.base.app_id)),
                ("redirect_uri", Some(&self.base.callback)),
                ("scope", Some(&scope)),
                ("state", Some(&state)),
            ])
        )
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let url = format!(
                "http://localhost/{VERSION}/mock/tests/general/oauth2/token?{}",
                query(&[
                    ("client_id", Some(&self.base.app_id)),
                    ("redirect_uri", Some(&self.base.callback)),
                    ("client_secret", Some(&self.base.app_secret)),
                    ("code", Some(code)),
                ])
            );
            let answer = self.base.request(GET, &url, &[], "").await?;
            self.tokens = Self::array(&answer)?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let url = format!(
            "http://localhost/{VERSION}/mock/tests/general/oauth2/token?{}",
            query(&[
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&self.base.app_secret)),
                ("refresh_token", Some(refresh_token)),
                ("grant_type", Some("refresh_token")),
            ])
        );
        let answer = self.base.request(GET, &url, &[], "").await?;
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
        Ok(field(self.user(access_token).await?, "email"))
    }

    async fn is_email_verified(&mut self, access_token: &str) -> Outcome<bool> {
        // `$user['verified'] ?? true` as a `bool` return type casts it.
        Ok(match self.user(access_token).await?.get("verified") {
            None | Some(Json::Null) => true,
            Some(value) => !empty(Some(value)),
        })
    }

    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "name"))
    }

    async fn user_photo(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "photo"))
    }

    fn is_link_only(&self) -> bool {
        self.variant == Variant::LinkOnly
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_url_carries_the_state_as_json() {
        let mut state = Map::new();
        state.insert("success".into(), Json::String("http://localhost/ok".into()));
        state.insert("token".into(), Json::Bool(false));
        let mock = Mock::new(Variant::Mock, "1", "123456", "http://localhost/cb", state, &[]);
        assert_eq!(
            mock.login_url("test"),
            "http://localhost/v1/mock/tests/general/oauth2?client_id=1&redirect_uri=http%3A%2F%2Flocalhost%2Fcb\
             &scope=email&state=%7B%22success%22%3A%22http%3A%5C%2F%5C%2Flocalhost%5C%2Fok%22%2C%22token%22%3Afalse%7D"
        );
        assert!(Mock::new(Variant::LinkOnly, "", "", "", Map::new(), &[]).is_link_only());
        assert!(!Mock::new(Variant::NoEmail, "", "", "", Map::new(), &[]).is_link_only());
    }
}
