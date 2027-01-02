//! Authentication of OpenRuntimes Jobs callbacks (`Appwrite\\Auth\\JobsSecret`).

use hmac::{Hmac, Mac};
use sha2::Sha256;

use super::hash_equals;

/// Verify the signature over the request bytes before decoding any of them.
pub fn verify(body: &[u8], signature: &str, secret: &str) -> bool {
    if matches!(secret, "" | "your-secret-key") || signature.is_empty() {
        return false;
    }

    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(body);
    hash_equals(&format!("sha256={}", hex::encode(mac.finalize().into_bytes())), signature)
}
