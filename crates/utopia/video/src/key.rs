//! The key a package is encrypted with.

use zeroize::Zeroizing;

use crate::process::MASK;
use crate::{Error, Result};

/// Hex characters of a key, and of its ID: 16 bytes each.
const SIZE: usize = 32;

/// A content key: its ID, which every manifest names, the key itself, and the IV
/// when every sample shares one.
///
/// The key is the one secret here. [`Debug`] leaves it out, nothing this crate
/// reports carries it, and it is wiped when the last copy is dropped.
#[derive(Clone)]
pub struct Key {
    id: String,
    value: Zeroizing<String>,
    iv: Option<String>,
}

impl Key {
    /// A key from hex: 32 characters for the ID and for the key, 16 or 32 for an IV.
    pub fn new(id: &str, value: &str, iv: Option<&str>) -> Result<Self> {
        Ok(Self {
            id: hex(id, &[SIZE], "Key ID")?,
            value: Zeroizing::new(hex(value, &[SIZE], "Key")?),
            iv: iv.map(|iv| hex(iv, &[16, SIZE], "Key IV")).transpose()?,
        })
    }

    /// The key ID, as 32 lowercase hex characters.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The key ID as a UUID, which is how DASH writes it.
    pub fn uuid(&self) -> String {
        let id = &self.id;
        format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..])
    }

    /// The key, as 32 lowercase hex characters.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// The IV every sample is encrypted with, when the key has one.
    pub fn iv(&self) -> Option<&str> {
        self.iv.as_deref()
    }

    /// `text` without the key. A packager that cannot use a key says which key that
    /// was.
    pub(crate) fn hide(&self, text: &str) -> String {
        text.replace(self.value.as_str(), MASK).replace(&self.value.to_uppercase(), MASK)
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Key").field("id", &self.id).field("value", &MASK).field("iv", &self.iv).finish()
    }
}

/// `value` in lowercase, when it is hex of one of `lengths`. What it was is not
/// repeated: it may be a key.
fn hex(value: &str, lengths: &[usize], what: &str) -> Result<String> {
    if lengths.contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(value.to_ascii_lowercase());
    }
    let lengths: Vec<String> = lengths.iter().map(usize::to_string).collect();
    Err(Error::input(format!("{what} must be {} hex characters", lengths.join(" or "))))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789ABCDEF0123456789abcdef";
    const VALUE: &str = "00112233445566778899AABBCCDDEEFF";

    #[test]
    fn a_key_is_hex_of_the_right_length() {
        let key = Key::new(ID, VALUE, Some("0f0e0d0c0b0a0908")).unwrap();
        assert_eq!((key.id(), key.value()), ("0123456789abcdef0123456789abcdef", "00112233445566778899aabbccddeeff"));
        assert_eq!(key.uuid(), "01234567-89ab-cdef-0123-456789abcdef");
        assert_eq!(key.iv(), Some("0f0e0d0c0b0a0908"));

        let refused = |id: &str, value: &str, iv: Option<&str>| Key::new(id, value, iv).unwrap_err().to_string();
        assert_eq!(refused("0123", VALUE, None), "Key ID must be 32 hex characters");
        assert_eq!(refused(ID, &VALUE.replace('0', "g"), None), "Key must be 32 hex characters");
        assert_eq!(refused(ID, VALUE, Some("0f0e")), "Key IV must be 16 or 32 hex characters");
    }

    #[test]
    fn a_key_is_never_shown() {
        let key = Key::new(ID, VALUE, None).unwrap();
        let shown = format!("{key:?}");
        assert!(shown.contains("0123456789abcdef0123456789abcdef") && shown.contains("***"), "{shown}");
        assert!(!shown.to_lowercase().contains(&VALUE.to_lowercase()), "{shown}");
        assert_eq!(
            key.hide("for key: 00112233445566778899aabbccddeeff, or 00112233445566778899AABBCCDDEEFF"),
            "for key: ***, or ***"
        );
    }
}
