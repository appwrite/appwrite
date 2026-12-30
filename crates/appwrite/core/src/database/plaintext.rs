//! `Appwrite\Encryption\Plaintext`: attributes that were stored as they are before they got the
//! `encrypt` filter. Their rows are encrypted one by one, so until all are, the filter also reads
//! a value that is not encrypted.

use std::sync::RwLock;

static ALLOWED: RwLock<Vec<(&str, &str)>> = RwLock::new(Vec::new());

/// `Plaintext::allow()`.
pub fn allow(collection: &'static str, attribute: &'static str) {
    let mut allowed = ALLOWED.write().unwrap_or_else(|e| e.into_inner());
    if !allowed.contains(&(collection, attribute)) {
        allowed.push((collection, attribute));
    }
}

/// `Plaintext::accepts()`: whether `value` is a value of such an attribute that is not encrypted yet.
pub(super) fn accepts(collection: &str, attribute: &str, value: &str) -> bool {
    let listed = (collection, attribute) == ("webhooks", "signatureKey")
        || ALLOWED.read().unwrap_or_else(|e| e.into_inner()).contains(&(collection, attribute));
    listed && crate::crypto::fields(value).is_none()
}

#[cfg(test)]
mod tests {
    use super::{accepts, allow};

    #[test]
    fn only_a_listed_attribute_may_hold_a_value_that_is_not_encrypted() {
        let sealed = crate::crypto::encrypt("server-key", "1", b"secret");
        for plain in ["", "secret", "1", "{}", r#"{"a":1}"#] {
            assert!(accepts("webhooks", "signatureKey", plain), "{plain}");
            assert!(!accepts("webhooks", "httpPass", plain), "{plain}");
        }
        assert!(!accepts("webhooks", "signatureKey", &sealed));
        assert!(!accepts("webhooks", "signatureKey", r#"{"key":"7:1"}"#));

        assert!(!accepts("checks", "body", "text"));
        allow("checks", "body");
        assert!(accepts("checks", "body", "text"));
    }
}
