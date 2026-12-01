//! Unsubscribe policy enforcement at the `utopia-mail` layer.
//!
//! Enforced by [`crate::Mailer`] before any [`crate::Provider`] is called so SMTP, Resend,
//! Mailgun, SendGrid, and custom providers all honor the exact same unsubscribe rules.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::message::Email;

type HmacSha256 = Hmac<Sha256>;

/// Base64url encoding of `{"typ":"JWT","alg":"HS256"}`.
const JWT_HEADER_B64: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9";

/// Permanent unsubscribe policy violation that prevents an email from being sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnsubscribeError {
    /// Template has no registered classification under the policy.
    #[error("Unknown mail unsubscribe policy: {template}")]
    UnknownPolicy {
        /// Unregistered template name.
        template: String,
    },
    /// Required RFC 8058 headers or token claims are missing, forged, or mismatched.
    #[error("Missing or invalid one-click unsubscribe headers: {template} ({reason})")]
    InvalidHeaders {
        /// Template name.
        template: String,
        /// Specific reason the headers were rejected.
        reason: String,
    },
    /// Invalid policy configuration (e.g. empty signing key or non-HTTPS URL prefix).
    #[error("Invalid unsubscribe policy configuration: {0}")]
    InvalidConfig(String),
    /// Generic policy refusal for custom [`Unsubscribe`] implementations.
    #[error("{0}")]
    Policy(String),
}

/// Unsubscribe policy evaluated by [`crate::Mailer::send`] before dispatching to a provider.
pub trait Unsubscribe: Send + Sync {
    /// Inspect `email` and return the final header map to deliver, or refuse sending.
    fn enforce(&self, email: &Email) -> Result<BTreeMap<String, String>, UnsubscribeError>;
}

impl<U: Unsubscribe + ?Sized> Unsubscribe for Arc<U> {
    fn enforce(&self, email: &Email) -> Result<BTreeMap<String, String>, UnsubscribeError> {
        (**self).enforce(email)
    }
}

impl<U: Unsubscribe + ?Sized> Unsubscribe for Box<U> {
    fn enforce(&self, email: &Email) -> Result<BTreeMap<String, String>, UnsubscribeError> {
        (**self).enforce(email)
    }
}

/// Pass-through policy that performs no unsubscribe enforcement.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoUnsubscribe;

impl Unsubscribe for NoUnsubscribe {
    fn enforce(&self, email: &Email) -> Result<BTreeMap<String, String>, UnsubscribeError> {
        Ok(email.headers.clone())
    }
}

/// Conditional wrapper that enforces `inner` only when `predicate(email)` is true and
/// passes through unchanged otherwise.
pub struct ConditionalUnsubscribe<U, F> {
    inner: U,
    predicate: F,
}

impl<U: fmt::Debug, F> fmt::Debug for ConditionalUnsubscribe<U, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConditionalUnsubscribe").field("inner", &self.inner).finish_non_exhaustive()
    }
}

impl<U, F> ConditionalUnsubscribe<U, F> {
    /// Wrap `inner` so it only runs when `predicate(email)` returns `true`.
    pub fn new(inner: U, predicate: F) -> Self {
        Self { inner, predicate }
    }

    /// Borrow the wrapped policy.
    pub fn inner(&self) -> &U {
        &self.inner
    }
}

impl<U, F> Unsubscribe for ConditionalUnsubscribe<U, F>
where
    U: Unsubscribe,
    F: Fn(&Email) -> bool + Send + Sync,
{
    fn enforce(&self, email: &Email) -> Result<BTreeMap<String, String>, UnsubscribeError> {
        if (self.predicate)(email) { self.inner.enforce(email) } else { Ok(email.headers.clone()) }
    }
}

/// Classification of an email template under [`OneClickPolicy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Classification {
    /// Subscribable email that MUST carry valid RFC 8058 one-click unsubscribe headers.
    Subscribable {
        /// RFC 2919 list-label identifier (ASCII alphanumeric / `-` / `_`).
        category: String,
        /// Human-readable category label for the `List-Id` display name.
        label: String,
    },
    /// Transactional email exempt from one-click unsubscribe requirements.
    Transactional,
}

/// Classifies email templates for [`OneClickPolicy`].
pub trait TemplateClassifier: Send + Sync {
    /// Classify a template identifier. Returning `None` refuses unknown templates.
    fn classify(&self, template: &str) -> Option<Classification>;

    /// Whether `category` is an accepted subscription category for unsubscribe tokens.
    fn is_known_category(&self, category: &str) -> bool;
}

/// Configuration for [`OneClickPolicy`].
///
/// Redacts `signing_key` and `verification_keys` in [`fmt::Debug`].
#[derive(Clone)]
pub struct OneClickConfig {
    /// Current HS256 signing key used to sign/re-sign unsubscribe tokens.
    pub signing_key: String,
    /// Additional previous signing keys accepted during key rotation.
    pub verification_keys: Vec<String>,
    /// When `true`, allows re-signing tokens produced with an already-rotated-out key (still
    /// validates JWT header and non-empty base64url signature). Defaults to `false`.
    pub allow_unverified_resign: bool,
    /// Full HTTPS URL prefix up to `token=` (RFC 8058 §3.2 requires `https://`).
    pub unsubscribe_url_prefix: String,
    /// Domain used in RFC 2919 `List-Id` headers (e.g. `lists.example.com`).
    pub list_id_domain: String,
    /// Brand prefix used in RFC 2919 `List-Id` display names.
    pub list_id_brand: String,
    /// Trailing `Feedback-ID` segment (e.g. `console:app`).
    pub feedback_id_suffix: String,
    /// Expected JWT `purpose` claim.
    pub token_purpose: String,
    /// Required JWT `scope` claim on outgoing subscribable mail.
    pub required_scope: String,
    /// All JWT `scope` values recognized as valid tokens.
    pub allowed_scopes: Vec<String>,
}

impl fmt::Debug for OneClickConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OneClickConfig")
            .field("signing_key", &"<redacted>")
            .field("verification_keys", &format!("[{} redacted]", self.verification_keys.len()))
            .field("allow_unverified_resign", &self.allow_unverified_resign)
            .field("unsubscribe_url_prefix", &self.unsubscribe_url_prefix)
            .field("list_id_domain", &self.list_id_domain)
            .field("list_id_brand", &self.list_id_brand)
            .field("feedback_id_suffix", &self.feedback_id_suffix)
            .field("token_purpose", &self.token_purpose)
            .field("required_scope", &self.required_scope)
            .field("allowed_scopes", &self.allowed_scopes)
            .finish()
    }
}

impl OneClickConfig {
    /// Create a [`OneClickConfig`] with strict HS256 verification enabled by default.
    pub fn new(
        signing_key: impl Into<String>,
        unsubscribe_url_prefix: impl Into<String>,
        list_id_domain: impl Into<String>,
        list_id_brand: impl Into<String>,
        feedback_id_suffix: impl Into<String>,
    ) -> Self {
        Self {
            signing_key: signing_key.into(),
            verification_keys: Vec::new(),
            allow_unverified_resign: false,
            unsubscribe_url_prefix: unsubscribe_url_prefix.into(),
            list_id_domain: list_id_domain.into(),
            list_id_brand: list_id_brand.into(),
            feedback_id_suffix: feedback_id_suffix.into(),
            token_purpose: "email-unsubscribe".to_owned(),
            required_scope: "user".to_owned(),
            allowed_scopes: vec!["user".to_owned(), "team".to_owned()],
        }
    }

    /// Add older signing keys accepted for verification during key rotation.
    pub fn with_verification_keys(mut self, keys: Vec<String>) -> Self {
        self.verification_keys = keys;
        self
    }

    /// Opt in to re-signing structurally valid tokens whose signing key has already been rotated
    /// out of `verification_keys` (intended only for trusted internal queues).
    pub fn with_allow_unverified_resign(mut self, allow: bool) -> Self {
        self.allow_unverified_resign = allow;
        self
    }

    fn validate(&self) -> Result<(), UnsubscribeError> {
        if self.signing_key.is_empty() {
            return Err(UnsubscribeError::InvalidConfig("signing_key must not be empty".into()));
        }
        if !self.unsubscribe_url_prefix.starts_with("https://") {
            return Err(UnsubscribeError::InvalidConfig(
                "unsubscribe_url_prefix must use https:// (RFC 8058 §3.2)".into(),
            ));
        }
        Ok(())
    }
}

/// RFC 8058 one-click unsubscribe, RFC 2919 `List-Id`, and `Feedback-ID` policy enforcer.
#[derive(Clone)]
pub struct OneClickPolicy<C> {
    classifier: C,
    config: OneClickConfig,
}

impl<C> fmt::Debug for OneClickPolicy<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OneClickPolicy").field("config", &self.config).finish_non_exhaustive()
    }
}

impl<C: TemplateClassifier> OneClickPolicy<C> {
    /// Create a new [`OneClickPolicy`].
    pub fn new(classifier: C, config: OneClickConfig) -> Self {
        Self { classifier, config }
    }

    /// Borrow the underlying [`TemplateClassifier`].
    pub fn classifier(&self) -> &C {
        &self.classifier
    }

    /// Mint an HS256 one-click unsubscribe JWT signed with the configured signing key.
    pub fn create_token(&self, scope: &str, id: &str, email: &str, category: &str) -> String {
        let payload = json!({
            "purpose": self.config.token_purpose,
            "scope": scope,
            "id": id,
            "email": email,
            "category": category,
            "exp": i64::MAX,
        });
        let payload_b64 = URL_SAFE_NO_PAD.encode(payload.to_string().as_bytes());
        let signing_input = format!("{JWT_HEADER_B64}.{payload_b64}");
        let mut mac =
            HmacSha256::new_from_slice(self.config.signing_key.as_bytes()).expect("HMAC accepts keys of any size");
        mac.update(signing_input.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        format!("{signing_input}.{sig_b64}")
    }

    /// Format the full `<url?token=...>` `List-Unsubscribe` header value for a token.
    pub fn format_list_unsubscribe(&self, token: &str) -> String {
        format!("<{}{token}>", self.config.unsubscribe_url_prefix)
    }

    fn verify_and_read_claims(&self, token: &str) -> Option<Claims> {
        let mut parts = token.split('.');
        let header_b64 = parts.next()?;
        let payload_b64 = parts.next()?;
        let sig_b64 = parts.next()?;
        if parts.next().is_some() || header_b64.is_empty() || payload_b64.is_empty() || sig_b64.is_empty() {
            return None;
        }

        // Validate JWT header declares HS256.
        let header_bytes = URL_SAFE_NO_PAD.decode(header_b64.as_bytes()).ok()?;
        let header_json: Value = serde_json::from_slice(&header_bytes).ok()?;
        if header_json.get("alg").and_then(Value::as_str) != Some("HS256") {
            return None;
        }

        let sig_bytes = URL_SAFE_NO_PAD.decode(sig_b64.as_bytes()).ok()?;
        if sig_bytes.is_empty() {
            return None;
        }

        let signing_input = format!("{header_b64}.{payload_b64}");
        let verified = self.verify_signature(signing_input.as_bytes(), &sig_bytes);
        if !verified && !self.config.allow_unverified_resign {
            return None;
        }

        let decoded = URL_SAFE_NO_PAD.decode(payload_b64.as_bytes()).ok()?;
        let claims: Value = serde_json::from_slice(&decoded).ok()?;
        let purpose = claims.get("purpose")?.as_str()?;
        let scope = claims.get("scope")?.as_str()?;
        let id = claims.get("id")?.as_str()?;
        let email = claims.get("email")?.as_str()?;
        let category = claims.get("category")?.as_str()?;

        if purpose != self.config.token_purpose
            || !self.config.allowed_scopes.iter().any(|s| s == scope)
            || !self.classifier.is_known_category(category)
            || id.is_empty()
            || email.is_empty()
        {
            return None;
        }

        Some(Claims {
            scope: scope.to_owned(),
            id: id.to_owned(),
            email: email.to_owned(),
            category: category.to_owned(),
        })
    }

    fn verify_signature(&self, signing_input: &[u8], signature: &[u8]) -> bool {
        let keys = std::iter::once(self.config.signing_key.as_str())
            .chain(self.config.verification_keys.iter().map(String::as_str).filter(|k| !k.is_empty()));
        for key in keys {
            let mut mac = HmacSha256::new_from_slice(key.as_bytes()).expect("HMAC accepts keys of any size");
            mac.update(signing_input);
            if mac.verify_slice(signature).is_ok() {
                return true;
            }
        }
        false
    }
}

impl<C: TemplateClassifier> Unsubscribe for OneClickPolicy<C> {
    fn enforce(&self, email: &Email) -> Result<BTreeMap<String, String>, UnsubscribeError> {
        self.config.validate()?;

        let template = email.template.as_deref().unwrap_or("");
        let classification = self
            .classifier
            .classify(template)
            .ok_or_else(|| UnsubscribeError::UnknownPolicy { template: template.to_owned() })?;

        // Preserve original header names while performing case-insensitive lookups/updates.
        let mut out = email.headers.clone();

        let feedback_kind = match classification {
            Classification::Subscribable { category, label } => {
                // Subscribable mail carries a user-specific signed unsubscribe token:
                // refuse multi-recipient sends so one user's token cannot leak to others.
                if email.to.len() != 1 || !email.cc.is_empty() || !email.bcc.is_empty() {
                    return Err(UnsubscribeError::InvalidHeaders {
                        template: template.to_owned(),
                        reason: "subscribable mail with one-click unsubscribe must have exactly one recipient"
                            .to_owned(),
                    });
                }
                if !is_valid_list_label(&category) {
                    return Err(UnsubscribeError::InvalidConfig(format!(
                        "category \"{category}\" is not a valid RFC 2919 list label"
                    )));
                }

                let recipient = email.to[0].email.as_str();
                let url = get_header_ci(&out, "list-unsubscribe").unwrap_or("");
                let prefix = format!("<{}", self.config.unsubscribe_url_prefix);
                let claims = url
                    .strip_prefix(&prefix)
                    .and_then(|rest| rest.strip_suffix('>'))
                    .and_then(|token| self.verify_and_read_claims(token));

                let post_ok = get_header_ci(&out, "list-unsubscribe-post") == Some("List-Unsubscribe=One-Click");

                let Some(claims) = claims.filter(|c| {
                    post_ok && c.scope == self.config.required_scope && c.email == recipient && c.category == category
                }) else {
                    return Err(UnsubscribeError::InvalidHeaders {
                        template: template.to_owned(),
                        reason: "missing, unverified, or mismatched RFC 8058 one-click headers".to_owned(),
                    });
                };

                let token = self.create_token(&claims.scope, &claims.id, &claims.email, &claims.category);
                set_header_ci(&mut out, "List-Unsubscribe", format!("{prefix}{token}>"));
                set_header_ci(&mut out, "List-Unsubscribe-Post", "List-Unsubscribe=One-Click".to_owned());
                let display = escape_quoted_string(&format!("{} {label}", self.config.list_id_brand));
                set_header_ci(
                    &mut out,
                    "List-Id",
                    format!("\"{display}\" <{category}.{}>", self.config.list_id_domain),
                );
                category
            }
            Classification::Transactional => {
                if get_header_ci(&out, "list-unsubscribe").is_none() {
                    remove_header_ci(&mut out, "list-id");
                }
                "transactional".to_owned()
            }
        };

        set_header_ci(
            &mut out,
            "Feedback-ID",
            format_feedback_id(&feedback_kind, template, &self.config.feedback_id_suffix),
        );
        Ok(out)
    }
}

struct Claims {
    scope: String,
    id: String,
    email: String,
    category: String,
}

fn get_header_ci<'a>(headers: &'a BTreeMap<String, String>, target: &str) -> Option<&'a str> {
    headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(target)).map(|(_, v)| v.as_str())
}

fn remove_header_ci(headers: &mut BTreeMap<String, String>, target: &str) {
    let keys: Vec<String> = headers.keys().filter(|k| k.eq_ignore_ascii_case(target)).cloned().collect();
    for key in keys {
        headers.remove(&key);
    }
}

fn set_header_ci(headers: &mut BTreeMap<String, String>, canonical: &str, value: String) {
    remove_header_ci(headers, canonical);
    headers.insert(canonical.to_owned(), value);
}

fn is_valid_list_label(label: &str) -> bool {
    !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn escape_quoted_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '"' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn format_feedback_id(kind: &str, template: &str, suffix: &str) -> String {
    let kind = kind.replace(':', "");
    let template = template.replace(':', "");
    format!("{kind}:{template}:{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::Recipient;

    struct DemoClassifier;

    impl TemplateClassifier for DemoClassifier {
        fn classify(&self, template: &str) -> Option<Classification> {
            match template {
                "billing-usage" => {
                    Some(Classification::Subscribable { category: "usageAlerts".into(), label: "usage alerts".into() })
                }
                "verification" => Some(Classification::Transactional),
                _ => None,
            }
        }

        fn is_known_category(&self, category: &str) -> bool {
            category == "usageAlerts"
        }
    }

    fn policy(key: &str, prev_keys: Vec<String>) -> OneClickPolicy<DemoClassifier> {
        OneClickPolicy::new(
            DemoClassifier,
            OneClickConfig::new(
                key,
                "https://cloud.appwrite.io/v1/console/email-unsubscribes?token=",
                "cloud.appwrite.io",
                "Appwrite",
                "console:appwrite",
            )
            .with_verification_keys(prev_keys),
        )
    }

    #[test]
    fn resigns_rotated_key_and_preserves_canonical_header_casing() {
        let old = policy("old-key", vec![]);
        let current = policy("new-key", vec!["old-key".into()]);
        let old_token = old.create_token("user", "u1", "ada@example.test", "usageAlerts");
        let email = Email::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("ada@example.test", "Ada"),
            "Usage",
            "<p>Usage</p>",
        )
        .with_template("billing-usage")
        .with_header("X-Custom-Trace", "abc123")
        .with_header("List-Unsubscribe", old.format_list_unsubscribe(&old_token))
        .with_header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click");

        let headers = current.enforce(&email).unwrap();
        assert_eq!(headers.get("X-Custom-Trace").map(String::as_str), Some("abc123"));
        assert_eq!(
            headers.get("List-Id").map(String::as_str),
            Some("\"Appwrite usage alerts\" <usageAlerts.cloud.appwrite.io>")
        );
        assert_eq!(headers.get("Feedback-ID").map(String::as_str), Some("usageAlerts:billing-usage:console:appwrite"));
        assert_ne!(headers.get("List-Unsubscribe").unwrap(), email.headers.get("List-Unsubscribe").unwrap());
    }

    #[test]
    fn rejects_forged_jwt_empty_key_http_prefix_and_multi_recipient_leak() {
        let current = policy("secret-key", vec![]);

        // Forged JWT signed with attacker key must be rejected by default.
        let attacker = policy("attacker-key", vec![]);
        let forged = attacker.create_token("user", "u1", "ada@example.test", "usageAlerts");
        let forged_email =
            Email::single(Recipient::new("noreply@appwrite.io"), Recipient::new("ada@example.test"), "Hi", "<p>Hi</p>")
                .with_template("billing-usage")
                .with_header("List-Unsubscribe", current.format_list_unsubscribe(&forged))
                .with_header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click");
        assert!(matches!(current.enforce(&forged_email), Err(UnsubscribeError::InvalidHeaders { .. })));

        // Multi-recipient subscribable mail must be rejected so token does not leak to CC/BCC.
        let valid_token = current.create_token("user", "u1", "ada@example.test", "usageAlerts");
        let multi =
            Email::single(Recipient::new("noreply@appwrite.io"), Recipient::new("ada@example.test"), "Hi", "<p>Hi</p>")
                .with_cc(vec![Recipient::new("other@example.test")])
                .with_template("billing-usage")
                .with_header("List-Unsubscribe", current.format_list_unsubscribe(&valid_token))
                .with_header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click");
        assert!(matches!(current.enforce(&multi), Err(UnsubscribeError::InvalidHeaders { .. })));

        // Non-HTTPS URL prefix or empty signing key must fail config validation.
        let insecure = OneClickPolicy::new(
            DemoClassifier,
            OneClickConfig::new("secret", "http://insecure.example/unsub?token=", "example.com", "Brand", "app"),
        );
        assert!(matches!(insecure.enforce(&multi), Err(UnsubscribeError::InvalidConfig(_))));

        let empty_key = policy("", vec![]);
        assert!(matches!(empty_key.enforce(&multi), Err(UnsubscribeError::InvalidConfig(_))));
    }

    #[test]
    fn redacts_signing_and_verification_keys_in_debug() {
        let p = policy("super-secret-signing-key", vec!["old-secret-key".into()]);
        let dbg = format!("{p:?}");
        assert!(!dbg.contains("super-secret-signing-key"));
        assert!(!dbg.contains("old-secret-key"));
        assert!(dbg.contains("<redacted>"));
    }

    #[test]
    fn strips_list_id_on_transactional_mail_without_unsubscribe_header() {
        let current = policy("secret", vec![]);
        let email = Email::single(
            Recipient::new("noreply@appwrite.io"),
            Recipient::new("ada@example.test"),
            "Verify",
            "<p>Verify</p>",
        )
        .with_template("verification")
        .with_header("List-Id", "<fake.example>");

        let headers = current.enforce(&email).unwrap();
        assert!(!headers.contains_key("List-Id"));
        assert_eq!(headers.get("Feedback-ID").map(String::as_str), Some("transactional:verification:console:appwrite"));
    }
}
