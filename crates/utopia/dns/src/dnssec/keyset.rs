//! The keys a zone publishes, signed ahead of time.

use std::fmt;

use php_std::encoding::{bin2hex, hex2bin};

use super::PublicKey;
use super::signature::{Draft, EXPIRATION, from_der};
use crate::Error;
use crate::message::Record;

/// The keys a zone publishes, signed by its main key ahead of time.
///
/// The parent's `DS` record names the main key, which can stay in a KMS. Its
/// signature here tells resolvers to trust the working keys, which sign the
/// zone's records, until it expires. After that they reject the whole zone,
/// so a new keyset has to replace it well before.
///
/// PHP and Rust read the keysets the other stored with [`Display`](fmt::Display).
///
/// PHP: `Utopia\DNS\DNSSEC\Keyset`.
#[derive(Debug, Clone, PartialEq)]
pub struct Keyset {
    keys: Vec<Record>,
    signature: Record,
    expires_at: u32,
}

impl Keyset {
    /// How long resolvers may keep the keys, in seconds, unless you choose
    /// another.
    pub const TTL: i64 = 3600;
    /// How long resolvers accept the signature, in seconds, unless you choose
    /// another.
    pub const VALIDITY: u32 = 604_800;

    /// Signs `main` and the `working` keys, which sign records. A key is
    /// published before it signs, and after it stops, while resolvers may
    /// hold the other.
    ///
    /// `sign` signs data with the main key: ECDSA with SHA-256, DER encoded,
    /// as KMSs do. Fails when the signature is not the main key's.
    ///
    /// PHP: `Keyset::sign()`.
    pub async fn sign(
        zone: &str,
        main: &PublicKey,
        working: &[PublicKey],
        ttl: i64,
        validity: u32,
        sign: impl AsyncFnOnce(&[u8]) -> Result<Vec<u8>, Error>,
    ) -> Result<Keyset, Error> {
        let zone = zone.to_ascii_lowercase();
        let keys: Vec<Record> = std::iter::once(main).chain(working).map(|key| key.to_record(&zone, ttl)).collect();
        let draft = Draft::new(&keys, main.tag(), zone.as_bytes(), validity)?;
        let der = sign(draft.data()).await?;
        // Resolvers would reject the zone
        let signature = from_der(&der)
            .filter(|_| main.verify(draft.data(), &der))
            .ok_or_else(|| Error::exception("The keyset was not signed by the main key"))?;
        Keyset::new(keys, draft.finish(&signature))
    }

    /// Loads a stored keyset.
    ///
    /// Fails with [`Error::InvalidArgument`] when it is something else.
    ///
    /// PHP: `Keyset::parse()`.
    pub fn parse(stored: &str) -> Result<Keyset, Error> {
        let mut lines = stored.split('\n');
        let (zone, ttl) = lines.next().and_then(|line| line.split_once(' ')).ok_or_else(invalid)?;
        let ttl: u32 = ttl.parse().map_err(|_| invalid())?;
        let record = |ty, rdata: &str| Record::new(zone, ty).with_ttl(i64::from(ttl)).with_rdata(rdata);
        let signature = record(Record::TYPE_RRSIG, lines.next_back().ok_or_else(invalid)?);
        let keys: Vec<Record> = lines.map(|rdata| record(Record::TYPE_DNSKEY, rdata)).collect();
        if keys.is_empty()
            || keys.iter().any(|key| hex2bin(key.rdata()).is_none_or(|rdata| rdata.len() <= EXPIRATION.end))
        {
            return Err(invalid());
        }
        Keyset::new(keys, signature)
    }

    fn new(keys: Vec<Record>, signature: Record) -> Result<Keyset, Error> {
        let rdata = hex2bin(signature.rdata()).ok_or_else(invalid)?;
        let expiration = rdata.get(EXPIRATION).and_then(|bytes| bytes.try_into().ok()).ok_or_else(invalid)?;
        Ok(Keyset { keys, signature, expires_at: u32::from_be_bytes(expiration) })
    }

    /// The zone the keys belong to.
    pub fn zone(&self) -> &[u8] {
        self.signature.name()
    }

    /// The `DNSKEY` records, the main key first.
    pub fn keys(&self) -> &[Record] {
        &self.keys
    }

    /// The main key's `RRSIG` record over [`Keyset::keys`].
    pub fn signature(&self) -> &Record {
        &self.signature
    }

    /// When resolvers stop accepting the keyset, as a Unix timestamp.
    ///
    /// PHP: `$expiresAt`.
    pub fn expires_at(&self) -> u32 {
        self.expires_at
    }

    /// The main key, which the parent's `DS` record has to name.
    ///
    /// Fails with [`Error::InvalidArgument`] when a stored keyset has
    /// something else in its place.
    ///
    /// PHP: `main()`.
    pub fn main(&self) -> Result<PublicKey, Error> {
        PublicKey::from_record(&self.keys[0])
    }

    /// Whether resolvers accept the keyset now, once they trust its main key.
    /// [`Keyset::parse`] doesn't check this.
    ///
    /// PHP: `verify()`.
    pub fn verify(&self) -> bool {
        self.main().is_ok_and(|main| {
            Draft::of(&self.signature, &self.keys, main.tag(), self.zone())
                .is_some_and(|(draft, integers)| main.verify_integers(draft.data(), &integers))
        })
    }

    /// Whether the keyset publishes `key`.
    pub fn contains(&self, key: &PublicKey) -> bool {
        let rdata = bin2hex(key.public());
        self.keys.iter().any(|record| record.rdata() == rdata.as_bytes())
    }
}

impl fmt::Display for Keyset {
    /// Writes the keyset for storage. It holds nothing secret.
    ///
    /// PHP: `toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", String::from_utf8_lossy(self.zone()), self.signature.ttl())?;
        for record in self.keys.iter().chain([&self.signature]) {
            write!(f, "\n{}", String::from_utf8_lossy(record.rdata()))?;
        }
        Ok(())
    }
}

fn invalid() -> Error {
    Error::invalid("Invalid DNSSEC keyset")
}
