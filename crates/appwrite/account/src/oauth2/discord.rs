//! Discord (`src/Appwrite/Auth/OAuth2/Discord.php`). Its secret is the client secret, or JSON
//! `{"clientSecret": ..., "prompt": [...]}`.

use async_trait::async_trait;
use serde_json::{Map, Value as Json};

use appwrite_core::Error;

use super::{Failure, GET, OAuth2, Outcome, POST, Provider, empty, field, is_true, query, text, urlencode};

/// `$endpoint`.
const ENDPOINT: &str = "https://discordapp.com/api";

/// `Content-Type: application/x-www-form-urlencoded`, which the token requests name.
const FORM: [(&str, &str); 1] = [("Content-Type", "application/x-www-form-urlencoded")];

pub(crate) struct Discord {
    base: OAuth2,
    user: Map<String, Json>,
    tokens: Map<String, Json>,
}

impl Discord {
    pub(crate) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&["identify", "email"], app_id, app_secret, callback, state, scopes);
        Self { base, user: Map::new(), tokens: Map::new() }
    }

    /// `getPrompt()`: `\implode(' ', $secret['prompt'] ?? [])`.
    fn prompt(&self) -> String {
        match self.base.app_secret_object().get("prompt") {
            Some(Json::Array(items)) => items.iter().map(text).collect::<Vec<_>>().join(" "),
            Some(Json::Object(items)) => items.values().map(text).collect::<Vec<_>>().join(" "),
            _ => String::new(),
        }
    }

    /// `\json_decode($answer, true)` into an `array` property: anything else is PHP's `TypeError`.
    fn array(answer: &str) -> Outcome<Map<String, Json>> {
        super::assoc(answer).ok_or_else(|| Failure::Server(Error::internal("Discord did not answer JSON.")))
    }

    /// `getUser($accessToken)`: `/users/@me`, fetched once, then kept.
    async fn user(&mut self, access_token: &str) -> Outcome<&Map<String, Json>> {
        if self.user.is_empty() {
            let authorization = format!("Bearer {}", urlencode(access_token));
            let url = format!("{ENDPOINT}/users/@me");
            let answer = self.base.request(GET, &url, &[("Authorization", authorization.as_str())], "").await?;
            self.user = Self::array(&answer)?;
        }
        Ok(&self.user)
    }
}

/// `\intval($value)` of a string: its leading integer, saturated, `0` without one.
fn intval(value: &str) -> i64 {
    let value = value.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let (negative, digits) = match value.as_bytes().first() {
        Some(b'-') => (true, &value[1..]),
        Some(b'+') => (false, &value[1..]),
        _ => (false, value),
    };
    let mut number: i64 = 0;
    for digit in digits.bytes().take_while(u8::is_ascii_digit) {
        let digit = i64::from(digit - b'0');
        number = if negative {
            number.saturating_mul(10).saturating_sub(digit)
        } else {
            number.saturating_mul(10).saturating_add(digit)
        };
    }
    number
}

/// `getUserPhoto()`'s URL for a user: their avatar (animated ones as GIF), else the default
/// avatar their id (new usernames) or discriminator (legacy ones) picks.
fn photo(user: &Map<String, Json>) -> String {
    let id = field(user, "id");
    let avatar = field(user, "avatar");
    if id.is_empty() {
        return String::new();
    }
    if !avatar.is_empty() {
        let extension = if avatar.starts_with("a_") { "gif" } else { "png" };
        return format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.{extension}?size=512");
    }
    let index = match user.get("discriminator") {
        None | Some(Json::Null) => (intval(&id) >> 22) % 6,
        Some(Json::String(discriminator)) if discriminator == "0" => (intval(&id) >> 22) % 6,
        Some(Json::Number(number)) => number.as_i64().unwrap_or_else(|| number.as_f64().unwrap_or(0.0) as i64) % 5,
        Some(Json::Bool(flag)) => i64::from(*flag) % 5,
        Some(discriminator) => intval(&text(discriminator)) % 5,
    };
    format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
}

#[async_trait]
impl Provider for Discord {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let state = self.base.state_json();
        let scope = self.base.scope();
        let prompt = self.prompt();
        format!(
            "{ENDPOINT}/oauth2/authorize?{}",
            query(&[
                ("response_type", Some("code")),
                ("client_id", Some(&self.base.app_id)),
                ("state", Some(&state)),
                ("scope", Some(&scope)),
                ("redirect_uri", Some(&self.base.callback)),
                ("prompt", Some(prompt.as_str()).filter(|p| !p.is_empty() && *p != "0")),
            ])
        )
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let secret = self.base.client_secret();
            let scope = self.base.scope();
            let payload = query(&[
                ("grant_type", Some("authorization_code")),
                ("code", Some(code)),
                ("redirect_uri", Some(&self.base.callback)),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&secret)),
                ("scope", Some(&scope)),
            ]);
            let answer = self.base.request(POST, &format!("{ENDPOINT}/oauth2/token"), &FORM, &payload).await?;
            self.tokens = Self::array(&answer)?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let secret = self.base.client_secret();
        let payload = query(&[
            ("grant_type", Some("refresh_token")),
            ("refresh_token", Some(refresh_token)),
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&secret)),
        ]);
        let answer = self.base.request(POST, &format!("{ENDPOINT}/oauth2/token"), &FORM, &payload).await?;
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
        Ok(is_true(self.user(access_token).await?.get("verified")))
    }

    async fn user_name(&mut self, access_token: &str) -> Outcome<String> {
        Ok(field(self.user(access_token).await?, "username"))
    }

    async fn user_photo(&mut self, access_token: &str) -> Outcome<String> {
        Ok(photo(self.user(access_token).await?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(json: &str) -> Map<String, Json> {
        super::super::assoc(json).unwrap()
    }

    #[test]
    fn the_photo_is_the_avatar_or_a_default_one() {
        assert_eq!(
            photo(&user(r#"{"id":"80351110224678912","avatar":"8342729096ea3675442027381ff50dfe"}"#)),
            "https://cdn.discordapp.com/avatars/80351110224678912/8342729096ea3675442027381ff50dfe.png?size=512"
        );
        assert_eq!(
            photo(&user(r#"{"id":"1","avatar":"a_123"}"#)),
            "https://cdn.discordapp.com/avatars/1/a_123.gif?size=512"
        );
        assert_eq!(
            photo(&user(r#"{"id":"80351110224678912","avatar":null,"discriminator":"0"}"#)),
            "https://cdn.discordapp.com/embed/avatars/5.png"
        );
        assert_eq!(
            photo(&user(r#"{"id":"80351110224678912","discriminator":"1337"}"#)),
            "https://cdn.discordapp.com/embed/avatars/2.png"
        );
        assert_eq!(photo(&user(r#"{"avatar":"x"}"#)), "");
    }

    #[test]
    fn the_login_url_prompts_only_when_the_secret_asks() {
        let discord = Discord::new("app", "plain", "https://cb", Map::new(), &[]);
        let url = discord.login_url("test");
        assert!(url.starts_with("https://discordapp.com/api/oauth2/authorize?response_type=code&client_id=app&state="));
        assert!(url.ends_with("&scope=identify+email&redirect_uri=https%3A%2F%2Fcb"), "{url}");
        assert_eq!(discord.base.client_secret(), "plain");
        let prompted = Discord::new("app", r#"{"clientSecret":"cs","prompt":["none"]}"#, "", Map::new(), &[]);
        assert!(prompted.login_url("test").ends_with("&prompt=none"));
        assert_eq!(prompted.base.client_secret(), "cs");
    }

    #[test]
    fn intval_takes_the_leading_integer() {
        assert_eq!(intval("12ab"), 12);
        assert_eq!(intval(" -7"), -7);
        assert_eq!(intval("x"), 0);
        assert_eq!(intval("99999999999999999999"), i64::MAX);
    }
}
