//! Sign in with Apple (`src/Appwrite/Auth/OAuth2/Apple.php`). Its secret is JSON
//! `{"p8": <PEM key>, "keyID": ..., "teamID": ...}`, and the client secret Apple takes is an
//! ES256 JWT signed with that key. The user comes from the claims of the `id_token`.

use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use p256::ecdsa::signature::Signer as _;
use p256::pkcs8::DecodePrivateKey as _;
use serde_json::{Map, Value as Json, json};

use appwrite_core::Error;

use super::{Failure, OAuth2, Outcome, POST, Provider, empty, field, is_true, query};

/// `Content-Type: application/x-www-form-urlencoded`, which the token requests name.
const FORM: [(&str, &str); 1] = [("Content-Type", "application/x-www-form-urlencoded")];

/// The token endpoint.
const TOKEN_URL: &str = "https://appleid.apple.com/auth/token";

/// The PEM labels of a PKCS#8 and of a SEC1 private key.
const PKCS8_LABEL: &str = "PRIVATE KEY";
const SEC1_LABEL: &str = "EC PRIVATE KEY";

pub(crate) struct Apple {
    base: OAuth2,
    tokens: Map<String, Json>,
    claims: Map<String, Json>,
}

impl Apple {
    pub(crate) fn new(
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let base = OAuth2::new(&["name", "email"], app_id, app_secret, callback, state, scopes);
        Self { base, tokens: Map::new(), claims: Map::new() }
    }

    /// `\json_decode($answer, true)` into an `array` property: anything else is PHP's `TypeError`.
    fn array(answer: &str, what: &'static str) -> Outcome<Map<String, Json>> {
        super::assoc(answer).ok_or_else(|| Failure::Server(Error::internal(what)))
    }

    /// The claims of the `id_token` in `tokens`: its second segment, `\base64_decode`d (not
    /// strictly, as PHP does) and decoded as JSON. Without one, PHP decodes `''`, whose `null`
    /// is a `TypeError` on the `array` property, as any other non-array is.
    fn claims(tokens: &Map<String, Json>) -> Outcome<Map<String, Json>> {
        let id_token = tokens.get("id_token").filter(|token| !token.is_null()).map(super::text);
        let segment = match &id_token {
            Some(token) => token.split('.').nth(1).map(str::to_owned),
            None => Some(String::new()),
        };
        let Some(segment) = segment else {
            return Ok(Map::new());
        };
        let decoded = php_std::encoding::base64_decode(segment.as_bytes(), false).unwrap_or_default();
        Self::array(&String::from_utf8_lossy(&decoded), "Apple's id_token carries no claims.")
    }

    /// `getAppSecret()`: the client secret JWT, or `''` where `openssl_sign` fails (a key PHP's
    /// OpenSSL cannot read). A secret that is no JSON array is PHP's `Invalid secret`.
    fn app_secret(&self) -> Outcome<String> {
        let secret = match serde_json::from_str::<Json>(&self.base.app_secret) {
            Ok(Json::Object(secret)) => secret,
            Ok(Json::Array(items)) => items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
            _ => return Err(Failure::Server(Error::internal("Invalid secret"))),
        };
        let keyfile = field(&secret, "p8");
        let key_id = secret.get("keyID").cloned().unwrap_or(Json::String(String::new()));
        let team_id = secret.get("teamID").cloned().unwrap_or(Json::String(String::new()));
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        let headers = json!({ "alg": "ES256", "kid": key_id });
        let claims = json!({
            "iss": team_id,
            "iat": now,
            "exp": now + 86400 * 180,
            "aud": "https://appleid.apple.com",
            "sub": self.base.app_id,
        });
        let Some(key) = signing_key(&keyfile) else {
            return Ok(String::new());
        };
        let payload = format!("{}.{}", encode(php_json(&headers).as_bytes()), encode(php_json(&claims).as_bytes()));
        // `fromDER($signature, 64)` makes `R || S` of OpenSSL's DER signature: the fixed form.
        let signature: p256::ecdsa::Signature = key.sign(payload.as_bytes());
        Ok(format!("{payload}.{}", encode(&signature.to_bytes())))
    }
}

/// `\json_encode($value)`.
fn php_json(value: &Json) -> String {
    php_std::json::to_string(value, php_std::json::Flags::NONE).unwrap_or_default()
}

/// `encode($data)`: base64url without padding.
fn encode(data: &[u8]) -> String {
    php_std::encoding::base64_encode(data).replace('+', "-").replace('/', "_").replace('=', "")
}

/// `\openssl_pkey_get_private($keyfile)` for the P-256 key a `.p8` file holds: the first PEM
/// block that is a PKCS#8 or SEC1 private key. OpenSSL skips a byte order mark before it.
fn signing_key(pem: &str) -> Option<p256::ecdsa::SigningKey> {
    let mut lines = pem.strip_prefix('\u{feff}').unwrap_or(pem).lines().map(str::trim);
    while let Some(line) = lines.next() {
        let Some(label) = line.strip_prefix("-----BEGIN ").and_then(|l| l.strip_suffix("-----")) else {
            continue;
        };
        let body: String = lines.by_ref().take_while(|line| !line.starts_with("-----END ")).collect();
        let der = php_std::encoding::base64_decode(body.as_bytes(), true)?;
        return match label {
            PKCS8_LABEL => p256::ecdsa::SigningKey::from_pkcs8_der(&der).ok(),
            SEC1_LABEL => p256::SecretKey::from_sec1_der(&der).ok().map(|key| p256::ecdsa::SigningKey::from(&key)),
            _ => continue,
        };
    }
    None
}

#[async_trait]
impl Provider for Apple {
    fn base_mut(&mut self) -> &mut OAuth2 {
        &mut self.base
    }

    fn login_url(&self, _signing_key: &str) -> String {
        let state = self.base.state_json();
        let scope = self.base.scope();
        format!(
            "https://appleid.apple.com/auth/authorize?{}",
            query(&[
                ("client_id", Some(&self.base.app_id)),
                ("redirect_uri", Some(&self.base.callback)),
                ("state", Some(&state)),
                ("response_type", Some("code")),
                ("response_mode", Some("form_post")),
                ("scope", Some(&scope)),
            ])
        )
    }

    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>> {
        if self.tokens.is_empty() {
            let secret = self.app_secret()?;
            let payload = query(&[
                ("grant_type", Some("authorization_code")),
                ("code", Some(code)),
                ("client_id", Some(&self.base.app_id)),
                ("client_secret", Some(&secret)),
                ("redirect_uri", Some(&self.base.callback)),
            ]);
            let answer = self.base.request(POST, TOKEN_URL, &FORM, &payload).await?;
            self.tokens = Self::array(&answer, "Apple did not answer JSON.")?;
            self.claims = Self::claims(&self.tokens)?;
        }
        Ok(self.tokens.clone())
    }

    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>> {
        let secret = self.app_secret()?;
        let payload = query(&[
            ("grant_type", Some("refresh_token")),
            ("refresh_token", Some(refresh_token)),
            ("client_id", Some(&self.base.app_id)),
            ("client_secret", Some(&secret)),
        ]);
        let answer = self.base.request(POST, TOKEN_URL, &FORM, &payload).await?;
        self.tokens = Self::array(&answer, "Apple did not answer JSON.")?;
        if empty(self.tokens.get("refresh_token")) {
            self.tokens.insert("refresh_token".into(), Json::String(refresh_token.to_owned()));
        }
        self.claims = Self::claims(&self.tokens)?;
        Ok(self.tokens.clone())
    }

    async fn user_id(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(field(&self.claims, "sub"))
    }

    async fn user_email(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(field(&self.claims, "email"))
    }

    async fn is_email_verified(&mut self, _access_token: &str) -> Outcome<bool> {
        Ok(is_true(self.claims.get("email_verified")))
    }

    async fn user_name(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(String::new())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use p256::ecdsa::signature::Verifier as _;
    use p256::pkcs8::EncodePrivateKey as _;

    use super::*;

    /// A throwaway P-256 key made in the test, wrapped as the PEM of an Apple `.p8` file.
    pub(in crate::oauth2) fn p8() -> (p256::ecdsa::SigningKey, String) {
        let key = p256::ecdsa::SigningKey::from_slice(&[7u8; 32]).unwrap();
        let der = key.to_pkcs8_der().unwrap();
        let pem = pem(PKCS8_LABEL, der.as_bytes());
        (key, pem)
    }

    /// `der` as a PEM block.
    fn pem(label: &str, der: &[u8]) -> String {
        let body = php_std::encoding::base64_encode(der);
        let lines: Vec<&str> = body.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap()).collect();
        format!("-----BEGIN {label}-----\n{}\n-----END {label}-----\n", lines.join("\n"))
    }

    #[test]
    fn the_client_secret_is_an_es256_jwt_apple_can_verify() {
        let (key, pem) = p8();
        let secret = php_json(&json!({ "p8": pem, "keyID": "KEY", "teamID": "TEAM" }));
        let apple = Apple::new("com.example.app", &secret, "", Map::new(), &[]);
        let jwt = apple.app_secret().ok().unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        let decode = |part: &str| {
            let standard = part.replace('-', "+").replace('_', "/");
            php_std::encoding::base64_decode(standard.as_bytes(), false).unwrap()
        };
        assert_eq!(decode(parts[0]), br#"{"alg":"ES256","kid":"KEY"}"#);
        let claims: Json = serde_json::from_slice(&decode(parts[1])).unwrap();
        assert_eq!(claims["iss"], "TEAM");
        assert_eq!(claims["sub"], "com.example.app");
        assert_eq!(claims["aud"], "https://appleid.apple.com");
        assert_eq!(claims["exp"].as_u64().unwrap() - claims["iat"].as_u64().unwrap(), 86400 * 180);
        let signature = p256::ecdsa::Signature::from_slice(&decode(parts[2])).unwrap();
        let signed = format!("{}.{}", parts[0], parts[1]);
        assert!(key.verifying_key().verify(signed.as_bytes(), &signature).is_ok());
    }

    /// The key of 32 bytes `7` in the forms OpenSSL writes, and the PKCS#8 whose inner key names the
    /// curve too. PHP's OpenSSL reads the forms this expects to be read, and none of the others.
    #[test]
    fn a_key_is_read_in_the_forms_php_reads() {
        let point = p8().0.verifying_key().to_sec1_point(false);
        let curve: &[u8] = b"\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07";
        let algorithm = [b"\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01", curve].concat();
        let scalar: &[u8] = &[7; 32];
        let public = [b"\xa1\x44\x03\x42\x00", point.as_bytes()].concat();
        let sec1 = [b"\x30\x77\x02\x01\x01\x04\x20", scalar, b"\xa0\x0a", curve, &public].concat();
        let short = [b"\x30\x6b\x02\x01\x01\x04\x20", scalar, &public].concat();
        let pkcs8 = [b"\x30\x81\x87\x02\x01\x00", algorithm.as_slice(), b"\x04\x6d", &short].concat();
        let named = [b"\x30\x81\x93\x02\x01\x00", algorithm.as_slice(), b"\x04\x79", &sec1].concat();
        assert_eq!((sec1.len(), pkcs8.len(), named.len()), (121, 138, 150));

        let pkcs8 = pem(PKCS8_LABEL, &pkcs8);
        let named = pem(PKCS8_LABEL, &named);
        let sec1 = pem(SEC1_LABEL, &sec1);
        let parameters = format!("{}{sec1}", pem("EC PARAMETERS", curve));
        let crlf = |pem: &str| pem.replace('\n', "\r\n");
        let mut wrong = Vec::new();
        for (form, pem, reads) in [
            ("PKCS#8", pkcs8.clone(), true),
            ("PKCS#8 with CRLF", crlf(&pkcs8), true),
            ("PKCS#8 without a last line end", pkcs8.trim_end().to_owned(), true),
            ("PKCS#8 with a named curve", named.clone(), true),
            ("PKCS#8 with a named curve and CRLF", crlf(&named), true),
            ("SEC1", sec1.clone(), true),
            ("SEC1 with CRLF", crlf(&sec1), true),
            ("SEC1 after its parameters", parameters.clone(), true),
            ("SEC1 after its parameters with CRLF", crlf(&parameters), true),
            ("a byte order mark", format!("\u{feff}{named}"), true),
            ("a byte order mark and CRLF", format!("\u{feff}{}", crlf(&named)), true),
            ("two byte order marks", format!("\u{feff}\u{feff}{named}"), false),
            ("a byte order mark on the second line", format!("\n\u{feff}{named}"), false),
            ("a byte order mark after a line of text", format!("text\n\u{feff}{named}"), false),
        ] {
            let key = signing_key(&pem);
            if key.is_some() != reads {
                wrong.push(form);
            }
            assert!(key.is_none_or(|key| key == p8().0), "{form} is another key");
        }
        assert_eq!(wrong, [""; 0]);
    }

    #[test]
    fn a_secret_without_a_readable_key_signs_nothing() {
        let apple = Apple::new("app", r#"{"p8":"nope"}"#, "", Map::new(), &[]);
        assert_eq!(apple.app_secret().ok().unwrap(), "");
        assert!(matches!(Apple::new("app", "plain", "", Map::new(), &[]).app_secret(), Err(Failure::Server(_))));
    }

    #[test]
    fn the_user_comes_from_the_id_token_claims() {
        let payload = php_std::encoding::base64_encode(br#"{"sub":"0001","email":"a@b.c","email_verified":"true"}"#);
        let tokens = super::super::assoc(&format!(r#"{{"id_token":"h.{payload}.s"}}"#)).unwrap();
        let claims = Apple::claims(&tokens).ok().unwrap();
        assert_eq!(field(&claims, "sub"), "0001");
        assert!(is_true(claims.get("email_verified")));
        assert!(matches!(Apple::claims(&Map::new()), Err(Failure::Server(_))));
        let unverified =
            php_std::encoding::base64_encode(br#"{"sub":"0001","email":"a@b.c","email_verified":"false"}"#);
        let tokens = super::super::assoc(&format!(r#"{{"id_token":"h.{unverified}.s"}}"#)).unwrap();
        assert!(!is_true(Apple::claims(&tokens).ok().unwrap().get("email_verified")));
        let one_segment = super::super::assoc(r#"{"id_token":"only"}"#).unwrap();
        assert!(Apple::claims(&one_segment).ok().unwrap().is_empty());
    }

    #[test]
    fn the_login_url_posts_the_form_back() {
        let apple = Apple::new("app", "{}", "https://cb", Map::new(), &[]);
        let url = apple.login_url("test");
        assert!(url.starts_with(
            "https://appleid.apple.com/auth/authorize?client_id=app&redirect_uri=https%3A%2F%2Fcb&state="
        ));
        assert!(url.ends_with("&response_type=code&response_mode=form_post&scope=name+email"), "{url}");
    }
}
