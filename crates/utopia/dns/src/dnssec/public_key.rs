//! The public half of a zone's DNSSEC key.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_ASN1, ECDSA_P256_SHA256_FIXED, EcdsaVerificationAlgorithm, UnparsedPublicKey,
};
use php_std::encoding::{bin2hex, hex2bin};
use rustls::pki_types::SubjectPublicKeyInfoDer;
use rustls::pki_types::pem::PemObject;

use super::Key;
use crate::Error;
use crate::message::{Record, domain};

/// What comes before the point in a P-256 public key (SubjectPublicKeyInfo,
/// RFC 5480).
const HEADER: [u8; 27] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce,
    0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00, 0x04,
];
const POINT: usize = 64;
const PROTOCOL: u8 = 3;
/// Bytes before the point in wire format.
const PREFIX: usize = 4;

/// The half of a zone's key that everyone may see. A main key kept in a KMS
/// has only this half here.
///
/// PHP: `Utopia\DNS\DNSSEC\PublicKey`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey {
    public: Vec<u8>,
}

impl PublicKey {
    /// The key with `point`, its two 32-byte coordinates, and
    /// [`Key::MAIN`] flags.
    ///
    /// Fails with [`Error::InvalidArgument`] when `point` has another length.
    ///
    /// PHP: `new PublicKey($point)`.
    pub fn new(point: &[u8]) -> Result<PublicKey, Error> {
        if point.len() != POINT {
            return Err(invalid());
        }
        let mut public = Key::MAIN.to_be_bytes().to_vec();
        public.extend_from_slice(&[PROTOCOL, Key::ALGORITHM]);
        public.extend_from_slice(point);
        Ok(PublicKey { public })
    }

    /// The key in `pem`, as a KMS returns it.
    ///
    /// Fails with [`Error::InvalidArgument`] when it is not a P-256 key.
    ///
    /// PHP: `PublicKey::fromPem()`.
    pub fn from_pem(pem: &str) -> Result<PublicKey, Error> {
        let der = SubjectPublicKeyInfoDer::from_pem_slice(pem.as_bytes()).map_err(|_| invalid())?;
        PublicKey::new(der.strip_prefix(&HEADER).ok_or_else(invalid)?)
    }

    /// The key in a `DNSKEY` record, as [`PublicKey::to_record`] returns it.
    ///
    /// Fails with [`Error::InvalidArgument`] when it is not a P-256 key.
    ///
    /// PHP: `PublicKey::fromRecord()`.
    pub fn from_record(record: &Record) -> Result<PublicKey, Error> {
        hex2bin(record.rdata())
            .filter(|public| public.len() == PREFIX + POINT && public[2..PREFIX] == [PROTOCOL, Key::ALGORITHM])
            .map(|public| PublicKey { public })
            .ok_or_else(invalid)
    }

    /// The same key with other flags: [`Key::MAIN`] or [`Key::WORKING`].
    ///
    /// PHP: `$flags`.
    pub fn with_flags(mut self, flags: u16) -> PublicKey {
        self.public[..2].copy_from_slice(&flags.to_be_bytes());
        self
    }

    /// The key as the zone publishes it, in wire format.
    pub fn public(&self) -> &[u8] {
        &self.public
    }

    /// The short number that signatures and `DS` records find the key by
    /// (RFC 4034 appendix B).
    pub fn tag(&self) -> u16 {
        let sum: u32 = self.public.chunks(2).map(|word| u32::from(u16::from_be_bytes([word[0], word[1]]))).sum();
        (sum + (sum >> 16)) as u16
    }

    /// The SHA-256 digest of the key, which the parent zone publishes in the
    /// `DS` record (RFC 4509), in upper-case hex.
    ///
    /// PHP: `digest()`.
    pub fn digest(&self, zone: &str) -> Result<String, Error> {
        let mut data = domain::encode(zone.to_ascii_lowercase().as_bytes())?;
        data.extend_from_slice(&self.public);
        Ok(bin2hex(digest(&SHA256, &data).as_ref()).to_ascii_uppercase())
    }

    /// The `DNSKEY` record that publishes the key in `zone`.
    ///
    /// PHP: `toRecord()`.
    pub fn to_record(&self, zone: impl AsRef<[u8]>, ttl: i64) -> Record {
        Record::new(zone, Record::TYPE_DNSKEY).with_ttl(ttl).with_rdata(bin2hex(&self.public))
    }

    /// Whether this key made `signature`, DER encoded as KMSs return it, over
    /// `data`.
    ///
    /// PHP: `verify()`.
    pub fn verify(&self, data: &[u8], signature: &[u8]) -> bool {
        self.verify_with(&ECDSA_P256_SHA256_ASN1, data, signature)
    }

    /// The same for the two 32-byte integers DNSSEC uses as signature.
    pub(super) fn verify_integers(&self, data: &[u8], signature: &[u8]) -> bool {
        self.verify_with(&ECDSA_P256_SHA256_FIXED, data, signature)
    }

    fn verify_with(&self, algorithm: &'static EcdsaVerificationAlgorithm, data: &[u8], signature: &[u8]) -> bool {
        let point = [&[4], &self.public[PREFIX..]].concat();
        UnparsedPublicKey::new(algorithm, point).verify(data, signature).is_ok()
    }
}

fn invalid() -> Error {
    Error::invalid("DNSSEC key must be a P-256 public key")
}
