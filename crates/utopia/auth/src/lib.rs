//! Password hash algorithms for checking passwords imported from other systems, and, behind
//! features, the rest of what signing users in takes.
//!
//! With no features, the crate has three algorithms: the scrypt KDF of RFC 7914
//! ([`scrypt`]), Firebase's modified scrypt ([`firebase`]), and the portable `$P$` and `$H$`
//! hashes of phpass ([`phpass`]). With them, users imported from Firebase Authentication, or
//! from apps that hash with phpass (WordPress, phpBB), keep their passwords. [`hash_equals`]
//! compares secrets in constant time, and [`random_bytes`] and [`password_salt`] draw secure
//! random bytes and salts.
//!
//! Feature `jwt` adds HS256 JSON Web Tokens. Feature `oauth2` adds OAuth2 request values without
//! the cryptography and random-token dependencies. Feature `service` adds the rest as Rust values:
//! a `Hash` trait over Argon2, bcrypt, scrypt, SHA, MD5 and the other algorithms (`hashes`),
//! proofs (passwords, one-time codes, tokens, passphrases), a session `Store`, RS256 JWTs and
//! WebAuthn passkeys; it also includes `oauth2`.
//!
//! # PHP
//!
//! This crate replaces `utopia-php/auth`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `scrypt()` of the PECL `scrypt` extension, called by `Utopia\Auth\Hashes\Scrypt` and `ScryptModified` | [`scrypt::scrypt`] |
//! | the modified scrypt `Hashes\ScryptModified` computes | [`firebase`] |
//! | the phpass pieces `Hashes\PHPass` implements | [`phpass`] |
//! | `random_bytes()`, `hash_equals()`, the salt `password_hash()` draws | [`random_bytes`], [`hash_equals`], [`password_salt`] |
//! | `Utopia\Auth\Hashes\*` | `hashes` (feature `service`) |
//! | `Utopia\Auth\Proof`, `Proofs\*` | `proofs` (feature `service`) |
//! | `Utopia\Auth\Issuer`, `Issuers\*`, `Verifier`, `Verifiers\*` | `jwt` (feature `jwt` or `service`) |
//! | `Utopia\Auth\OAuth2\*` | `oauth2` (feature `oauth2` or `service`) |
//! | `Utopia\Auth\Passkeys\*`, `Store` | `passkeys`, `Store` (feature `service`) |
//!
//! With no features, the crate has the algorithms of `Utopia\Auth\Hashes` that PHP itself does
//! not provide. The rest (`password_hash()`, `password_verify()`, `crypt()`, `hash()`) are
//! PHP's own functions, ported in `php-std`.
//!
//! Every function here returns what PHP returns for the same input, byte for byte, including
//! where PHP fails: [`scrypt::scrypt`] fails as `scrypt()` does, with its `Error`s, its
//! warnings and its `false`.
#![forbid(unsafe_code)]

pub mod firebase;
pub mod phpass;
pub mod scrypt;

// Pure-Rust HS256 JWTs (`jwt`) and full Rust services types (`service`).
// The PHP extension leaves both features off and builds the checks above alone.
#[cfg(any(feature = "jwt", feature = "oauth2", feature = "service"))]
mod error;
#[cfg(feature = "service")]
mod hash;
#[cfg(feature = "service")]
pub mod hashes;
#[cfg(any(feature = "jwt", feature = "service"))]
pub mod jwt;
#[cfg(any(feature = "oauth2", feature = "service"))]
pub mod oauth2;
#[cfg(feature = "service")]
mod options;
#[cfg(feature = "service")]
pub mod passkeys;
#[cfg(feature = "service")]
pub mod proofs;
#[cfg(feature = "service")]
pub mod random;
#[cfg(feature = "service")]
mod store;

#[cfg(any(feature = "jwt", feature = "oauth2", feature = "service"))]
pub use error::Error;
#[cfg(feature = "service")]
pub use hash::Hash;
#[cfg(feature = "service")]
pub use options::{OptionValue, Options};
#[cfg(feature = "service")]
pub use store::Store;

/// PHP `random_bytes($length)`: bytes from the operating system's CSPRNG.
///
/// # Panics
///
/// When the operating system cannot provide random bytes, where PHP throws its `Exception`
/// ("Could not gather sufficient random data").
#[must_use]
pub fn random_bytes(length: usize) -> Vec<u8> {
    let mut bytes = vec![0u8; length];
    getrandom::fill(&mut bytes).expect("the operating system provides random bytes");
    bytes
}

/// `php_password_make_salt($length)`, the salt `password_hash()` draws: `$length * 3 / 4 + 1`
/// random bytes in base64, `+` as `.`, cut to `$length` characters (22 for bcrypt, 16 for
/// Argon2, which hashes these characters as its salt).
#[must_use]
pub fn password_salt(length: usize) -> Vec<u8> {
    let encoded = php_std::encoding::base64_encode(&random_bytes(length * 3 / 4 + 1));
    encoded.bytes().take(length).map(|b| if b == b'+' { b'.' } else { b }).collect()
}

/// PHP `hash_equals($known, $user)`: false at once when the lengths differ (PHP leaks the
/// length too), otherwise a comparison whose time does not depend on where they differ.
#[must_use]
pub fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    if known.len() != user.len() {
        return false;
    }
    let difference = known.iter().zip(user).fold(0u8, |acc, (a, b)| acc | (a ^ b));
    // `black_box` keeps the compiler from turning the fold into an early-exit comparison.
    std::hint::black_box(difference) == 0
}

#[cfg(test)]
mod tests {
    use super::hash_equals;

    #[test]
    fn password_salts_are_php_salts() {
        for length in [16, 22] {
            let salt = super::password_salt(length);
            assert_eq!(salt.len(), length);
            assert!(salt.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'/'));
        }
    }

    #[test]
    fn hash_equals_is_php_hash_equals() {
        assert!(hash_equals(b"", b""));
        assert!(hash_equals(b"abc", b"abc"));
        assert!(!hash_equals(b"abc", b"abd"));
        assert!(!hash_equals(b"abc", b"ab"));
        assert!(!hash_equals(b"ab", b"abc"));
    }
}
