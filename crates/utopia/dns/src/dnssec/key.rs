//! A zone's DNSSEC key.

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use php_std::encoding::{base64_decode, base64_encode};
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::pki_types::pem::PemObject;

use super::PublicKey;
use crate::Error;
use crate::message::Record;

const TAG: usize = 16;

/// A zone's DNSSEC key: ECDSA P-256 with SHA-256 (RFC 6605). A zone has
/// either one key for everything, or a main key that only signs its
/// [`Keyset`](super::Keyset) and a working key that signs its records.
///
/// PHP and Rust read the keys the other stored.
///
/// ```
/// use utopia_dns::dnssec::Key;
///
/// let secret = [7; 32];
/// let stored = Key::encrypt(&Key::generate()?, &secret, "example.com")?;
///
/// let key = Key::decrypt(&stored, &secret, "example.com")?;
/// assert_eq!(key.digest("example.com")?.len(), 64);
/// assert!(Key::decrypt(&stored, &secret, "example.org").is_err());
/// # Ok::<(), utopia_dns::Error>(())
/// ```
///
/// ```php
/// use Utopia\DNS\DNSSEC\Key;
///
/// $secret = str_repeat("\x07", 32);
/// $stored = Key::encrypt(Key::generate(), $secret, 'example.com');
///
/// $key = Key::decrypt($stored, $secret, 'example.com');
/// var_dump(strlen($key->digest('example.com')) === 64); // bool(true)
/// ```
///
/// PHP: `Utopia\DNS\DNSSEC\Key`.
pub struct Key {
    pair: EcdsaKeyPair,
    public: PublicKey,
}

impl std::fmt::Debug for Key {
    /// Writes the key's tag, never the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Key").field("tag", &self.tag()).finish_non_exhaustive()
    }
}

impl Key {
    /// ECDSA P-256 with SHA-256, as DNSSEC numbers algorithms.
    pub const ALGORITHM: u8 = 13;
    /// SHA-256, as DNSSEC numbers digests.
    pub const DIGEST_TYPE: u8 = 2;
    /// Flags of a zone key that is a secure entry point: the parent's `DS` record names it.
    pub const MAIN: u16 = 257;
    /// Flags of a zone key that the main key vouches for in a [`Keyset`](super::Keyset).
    pub const WORKING: u16 = 256;

    /// The key in `private`, PEM encoded (PKCS#8).
    ///
    /// Fails with [`Error::InvalidArgument`] when it is not a P-256 key.
    ///
    /// PHP: `new Key($private)`.
    pub fn new(private: &str) -> Result<Key, Error> {
        let invalid = || Error::invalid("DNSSEC key must be a P-256 private key");
        let der = PrivatePkcs8KeyDer::from_pem_slice(private.as_bytes()).map_err(|_| invalid())?;
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, der.secret_pkcs8_der())
            .map_err(|_| invalid())?;

        // Without the byte that says the point is not compressed
        let public = PublicKey::new(&pair.public_key().as_ref()[1..])?;
        Ok(Key { pair, public })
    }

    /// The same key with other flags: [`Key::MAIN`] unless set.
    ///
    /// PHP: `$flags`.
    pub fn with_flags(mut self, flags: u16) -> Key {
        self.public = self.public.with_flags(flags);
        self
    }

    /// Creates a private key, PEM encoded.
    ///
    /// PHP: `Key::generate()`.
    pub fn generate() -> Result<String, Error> {
        let document = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING)
            .and_then(|pair| pair.to_pkcs8v1())
            .map_err(|_| Error::exception("Failed to generate DNSSEC key"))?;
        let encoded = base64_encode(document.as_ref());
        let mut pem = String::from("-----BEGIN PRIVATE KEY-----\n");
        for (i, character) in encoded.chars().enumerate() {
            if i > 0 && i % 64 == 0 {
                pem.push('\n');
            }
            pem.push(character);
        }
        pem.push_str("\n-----END PRIVATE KEY-----\n");
        Ok(pem)
    }

    /// Encrypts a private key for storage, with AES-256-GCM and a secret of
    /// 32 random bytes. It only decrypts for the same zone.
    ///
    /// PHP: `Key::encrypt()`.
    pub fn encrypt(private: &str, secret: &[u8], zone: &str) -> Result<String, Error> {
        let failed = || Error::exception("Failed to encrypt DNSSEC key");
        let cipher = cipher(secret)?;
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|_| failed())?;
        let mut data = private.as_bytes().to_vec();
        let tag = cipher
            .seal_in_place_separate_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(zone.to_ascii_lowercase()),
                &mut data,
            )
            .map_err(|_| failed())?;
        Ok(base64_encode(&[&nonce, tag.as_ref(), &data].concat()))
    }

    /// Loads a key that [`Key::encrypt`] stored.
    ///
    /// Fails with [`Error::InvalidArgument`] when the secret or the zone is
    /// not the one it was encrypted with.
    ///
    /// PHP: `Key::decrypt()`.
    pub fn decrypt(encrypted: &str, secret: &[u8], zone: &str) -> Result<Key, Error> {
        let failed = || Error::invalid("Failed to decrypt DNSSEC key");
        let cipher = cipher(secret)?;
        let data = base64_decode(encrypted.as_bytes(), true).ok_or_else(failed)?;
        let (nonce, data) = data.split_first_chunk::<NONCE_LEN>().ok_or_else(failed)?;
        let (tag, data) = data.split_first_chunk::<TAG>().ok_or_else(failed)?;
        let mut data = [data, tag].concat();
        let private = cipher
            .open_in_place(Nonce::assume_unique_for_key(*nonce), Aad::from(zone.to_ascii_lowercase()), &mut data)
            .map_err(|_| failed())?;
        Key::new(std::str::from_utf8(private).map_err(|_| failed())?)
    }

    /// The key as the zone publishes it, in wire format.
    pub fn public(&self) -> &[u8] {
        self.public.public()
    }

    /// The half of the key that everyone may see.
    ///
    /// PHP: `$publicKey`.
    pub fn public_key(&self) -> &PublicKey {
        &self.public
    }

    /// The short number that signatures and `DS` records find the key by
    /// (RFC 4034 appendix B).
    pub fn tag(&self) -> u16 {
        self.public.tag()
    }

    /// The SHA-256 digest of the key, which the parent zone publishes in the
    /// `DS` record (RFC 4509), in upper-case hex.
    ///
    /// PHP: `digest()`.
    pub fn digest(&self, zone: &str) -> Result<String, Error> {
        self.public.digest(zone)
    }

    /// The `DNSKEY` record that publishes the key in `zone`.
    ///
    /// PHP: `toRecord()`.
    pub fn to_record(&self, zone: impl AsRef<[u8]>, ttl: i64) -> Record {
        self.public.to_record(zone, ttl)
    }

    /// Signs `data`: the two 32-byte integers DNSSEC uses.
    ///
    /// PHP: `sign()`.
    pub fn sign(&self, data: &[u8]) -> Result<Vec<u8>, Error> {
        self.pair
            .sign(&SystemRandom::new(), data)
            .map(|signature| signature.as_ref().to_vec())
            .map_err(|_| Error::exception("Failed to sign with DNSSEC key"))
    }
}

fn cipher(secret: &[u8]) -> Result<LessSafeKey, Error> {
    UnboundKey::new(&AES_256_GCM, secret)
        .map(LessSafeKey::new)
        .map_err(|_| Error::invalid("DNSSEC secret must be 32 bytes"))
}
