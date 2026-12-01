//! Unsubscribe policy enforcement at the `utopia-mail` layer.
//!
//! Enforced by [`crate::Mailer`] before any [`crate::Provider`] is called so SMTP, Resend,
//! Mailgun, SendGrid, and custom providers all honor the exact same unsubscribe rules.

use std::collections::BTreeMap;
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
    #[error("Unknown mail unsubscribe policy: {template}")]
    UnknownPolicy { template: String },
    #[error("Missing or invalid one-click unsubscribe headers: {template}")]
    InvalidHeaders { template: String, reason: String },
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

impl<U, F> ConditionalUnsubscribe<U, F> {
    pub fn new(inner: U, predicate: F) -> Self {
        Self { inner, predicate }
    }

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
    Subscribable { category: String, label: String },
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
#[derive(Debug, Clone)]
pub struct OneClickConfig {
    /// Current HS256 signing key used to re-sign unsubscribe tokens on send.
    pub signing_key: String,
    /// Full URL prefix up to `token=` (e.g. `https://cloud.appwrite.io/v1/console/email-unsubscribes?token=`).
    pub unsubscribe_url_prefix: String,
    /// Domain used in RFC 2919 `List-Id` headers (e.g. `cloud.appwrite.io`).
    pub list_id_domain: String,
    /// Brand prefix used in RFC 2919 `List-Id` display names (e.g. `Appwrite`).
    pub list_id_brand: String,
    /// Trailing `Feedback-ID` segment (e.g. `console:appwrite`).
    pub feedback_id_suffix: String,
    /// Expected JWT `purpose` claim.
    pub token_purpose: String,
    /// Required JWT `scope` claim on outgoing subscribable mail (e.g. `"user"`).
    pub required_scope: String,
    /// All JWT `scope` values recognized as structurally valid tokens (e.g. `["user", "team"]`).
    pub allowed_scopes: Vec<String>,
}

impl OneClickConfig {
    pub fn new(
        signing_key: impl Into<String>,
        unsubscribe_url_prefix: impl Into<String>,
        list_id_domain: impl Into<String>,
        list_id_brand: impl Into<String>,
        feedback_id_suffix: impl Into<String>,
    ) -> Self {
        Self {
            signing_key: signing_key.into(),
            unsubscribe_url_prefix: unsubscribe_url_prefix.into(),
            list_id_domain: list_id_domain.into(),
            list_id_brand: list_id_brand.into(),
            feedback_id_suffix: feedback_id_suffix.into(),
            token_purpose: "email-unsubscribe".to_owned(),
            required_scope: "user".to_owned(),
            allowed_scopes: vec!["user".to_owned(), "team".to_owned()],
        }
    }
}

/// RFC 8058 one-click unsubscribe, RFC 2919 `List-Id`, and `Feedback-ID` policy enforcer.
#[derive(Debug, Clone)]
pub struct OneClickPolicy<C> {
    classifier: C,
    config: OneClickConfig,
}

impl<C: TemplateClassifier> OneClickPolicy<C> {
    pub fn new(classifier: C, config: OneClickConfig) -> Self {
        Self { classifier, config }
    }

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

    fn read_unverified_claims(&self, token: &str) -> Option<Claims> {
        let mut parts = token.split('.');
        let _header = parts.next()?;
        let payload_b64 = parts.next()?;
        let _sig = parts.next()?;
        if parts.next().is_some() {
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
}

impl<C: TemplateClassifier> Unsubscribe for OneClickPolicy<C> {
    fn enforce(&self, email: &Email) -> Result<BTreeMap<String, String>, UnsubscribeError> {
        let template = email.template.as_deref().unwrap_or("");
        let classification = self
            .classifier
            .classify(template)
            .ok_or_else(|| UnsubscribeError::UnknownPolicy { template: template.to_owned() })?;

        let recipient = email.primary_recipient().map(|r| r.email.as_str()).unwrap_or("");

        let mut out: BTreeMap<String, String> =
            email.headers.iter().map(|(k, v)| (k.to_ascii_lowercase(), v.clone())).collect();

        let feedback_kind = match classification {
            Classification::Subscribable { category, label } => {
                let url = out.get("list-unsubscribe").map(String::as_str).unwrap_or("");
                let prefix = format!("<{}", self.config.unsubscribe_url_prefix);
                // Unverified on purpose: the queue is trusted, and a producer holding a rotated-out
                // key must not drop queued mail. Re-signed with the current key below.
                let claims = url
                    .strip_prefix(&prefix)
                    .and_then(|rest| rest.strip_suffix('>'))
                    .and_then(|token| self.read_unverified_claims(token));

                let post_ok =
                    out.get("list-unsubscribe-post").map(String::as_str) == Some("List-Unsubscribe=One-Click");

                let Some(claims) = claims.filter(|c| {
                    post_ok && c.scope == self.config.required_scope && c.email == recipient && c.category == category
                }) else {
                    return Err(UnsubscribeError::InvalidHeaders {
                        template: template.to_owned(),
                        reason: "missing or mismatched RFC 8058 one-click headers or token claims".to_owned(),
                    });
                };

                let token = self.create_token(&claims.scope, &claims.id, &claims.email, &claims.category);
                out.insert("list-unsubscribe".to_owned(), format!("{prefix}{token}>"));
                out.insert(
                    "list-id".to_owned(),
                    format!("\"{} {}\" <{category}.{}>", self.config.list_id_brand, label, self.config.list_id_domain),
                );
                category
            }
            Classification::Transactional => {
                if !out.contains_key("list-unsubscribe") {
                    out.remove("list-id");
                }
                "transactional".to_owned()
            }
        };

        out.insert(
            "feedback-id".to_owned(),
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

fn format_feedback_id(kind: &str, template: &str, suffix: &str) -> String {
    let kind = kind.replace(':', "");
    let template = template.replace(':', "");
    format!("{kind}:{template}:{suffix}")
}

/// Build an inline HTML unsubscribe footer link matching `Appwrite\Mail\Unsubscribe::link()`.
/// Returns an empty string unless `url` starts with `http://` or `https://`.
pub fn unsubscribe_link(url: &str) -> String {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return String::new();
    }
    let escaped = escape_html(url);
    format!(r#"<a href="{escaped}" style="color: #76767C; text-decoration: underline;">Unsubscribe</a>"#)
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            _ => out.push(ch),
        }
    }
    out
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

    fn policy(key: &str) -> OneClickPolicy<DemoClassifier> {
        OneClickPolicy::new(
            DemoClassifier,
            OneClickConfig::new(
                key,
                "https://cloud.appwrite.io/v1/console/email-unsubscribes?token=",
                "cloud.appwrite.io",
                "Appwrite",
                "console:appwrite",
            ),
        )
    }

    #[test]
    fn resigns_subscribable_headers_and_sets_list_and_feedback_ids() {
        let old = policy("old-key");
        let current = policy("new-key");
        let old_token = old.create_token("user", "u1", "ada@example.test", "usageAlerts");
        let email = Email::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("ada@example.test", "Ada"),
            "Usage",
            "<p>Usage</p>",
        )
        .with_template("billing-usage")
        .with_header("List-Unsubscribe", old.format_list_unsubscribe(&old_token))
        .with_header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click");

        let headers = current.enforce(&email).unwrap();
        assert_eq!(
            headers.get("list-id").map(String::as_str),
            Some("\"Appwrite usage alerts\" <usageAlerts.cloud.appwrite.io>")
        );
        assert_eq!(headers.get("feedback-id").map(String::as_str), Some("usageAlerts:billing-usage:console:appwrite"));
        assert_ne!(headers.get("list-unsubscribe").unwrap(), email.headers.get("List-Unsubscribe").unwrap());
    }

    #[test]
    fn rejects_unknown_template_and_missing_unsubscribe_headers() {
        let current = policy("secret");
        let unknown =
            Email::single(Recipient::new("noreply@appwrite.io"), Recipient::new("ada@example.test"), "Hi", "<p>Hi</p>")
                .with_template("unknown-flow");
        assert!(matches!(current.enforce(&unknown), Err(UnsubscribeError::UnknownPolicy { .. })));

        let missing =
            Email::single(Recipient::new("noreply@appwrite.io"), Recipient::new("ada@example.test"), "Hi", "<p>Hi</p>")
                .with_template("billing-usage");
        assert!(matches!(current.enforce(&missing), Err(UnsubscribeError::InvalidHeaders { .. })));
    }

    #[test]
    fn strips_list_id_on_transactional_mail_without_unsubscribe_header() {
        let current = policy("secret");
        let email = Email::single(
            Recipient::new("noreply@appwrite.io"),
            Recipient::new("ada@example.test"),
            "Verify",
            "<p>Verify</p>",
        )
        .with_template("verification")
        .with_header("List-Id", "<fake.example>");

        let headers = current.enforce(&email).unwrap();
        assert!(!headers.contains_key("list-id"));
        assert_eq!(headers.get("feedback-id").map(String::as_str), Some("transactional:verification:console:appwrite"));
    }

    #[test]
    fn unsubscribe_link_validates_scheme_and_escapes() {
        assert_eq!(unsubscribe_link("javascript:alert(1)"), "");
        assert!(
            unsubscribe_link("https://example.test/unsub?a=1&b=\"2\"")
                .contains("https://example.test/unsub?a=1&amp;b=&quot;2&quot;")
        );
    }
}
