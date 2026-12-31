//! `RRSIG` records.

use std::ops::Range;
use std::time::{SystemTime, UNIX_EPOCH};

use php_std::encoding::{bin2hex, hex2bin};

use super::Key;
use crate::Error;
use crate::message::{Record, domain};

/// Signatures start in the past, so resolvers with a slow clock accept them.
const INCEPTION_OFFSET: u32 = 3600;

/// Where the times are in the record data.
pub(super) const EXPIRATION: Range<usize> = 8..12;
const INCEPTION: Range<usize> = 12..16;

/// Types whose record data holds names, signed in lower case (RFC 4034
/// section 6.2, RFC 6840 section 5.1).
const NAME_TYPES: [u16; 6] =
    [Record::TYPE_NS, Record::TYPE_CNAME, Record::TYPE_SOA, Record::TYPE_PTR, Record::TYPE_MX, Record::TYPE_SRV];

/// An `RRSIG` record over a set of records, waiting for its signature
/// (RFC 4034 section 3).
pub(super) struct Draft {
    record: Record,
    fields: Vec<u8>,
    data: Vec<u8>,
}

impl Draft {
    /// `records` share a name, type and TTL, and `tag` is the signing key's.
    /// Resolvers accept the signature for `validity` seconds.
    pub(super) fn new(records: &[Record], tag: u16, zone: &[u8], validity: u32) -> Result<Draft, Error> {
        let now = now();
        Draft::between(records, tag, zone, now.wrapping_sub(INCEPTION_OFFSET), now.wrapping_add(validity))
    }

    /// The draft of `signature`, to check it: `None` when resolvers would not
    /// accept it now, whoever signed it. Also returns the signature's two
    /// integers.
    pub(super) fn of(signature: &Record, records: &[Record], tag: u16, zone: &[u8]) -> Option<(Draft, Vec<u8>)> {
        let rdata = hex2bin(signature.rdata())?;
        let time = |range| Some(u32::from_be_bytes(rdata.get::<Range<usize>>(range)?.try_into().ok()?));
        let (expiration, inception) = (time(EXPIRATION)?, time(INCEPTION)?);
        if !(inception..expiration).contains(&now()) {
            return None;
        }
        let draft = Draft::between(records, tag, zone, inception, expiration).ok()?;
        let integers = rdata.strip_prefix(draft.fields.as_slice())?.to_vec();
        Some((draft, integers))
    }

    fn between(records: &[Record], tag: u16, zone: &[u8], inception: u32, expiration: u32) -> Result<Draft, Error> {
        let first = &records[0];
        let name = domain::encode(first.name())?;
        // The root and a leading wildcard label are not counted
        let labels = first.name().split(|&b| b == b'.').skip_while(|label| label.is_empty() || *label == b"*").count();

        let mut fields = first.ty().to_be_bytes().to_vec();
        fields.extend_from_slice(&[Key::ALGORITHM, labels as u8]);
        for number in [first.ttl() as u32, expiration, inception] {
            fields.extend_from_slice(&number.to_be_bytes());
        }
        fields.extend_from_slice(&tag.to_be_bytes());
        fields.extend_from_slice(&domain::encode(zone)?);

        let mut set: Vec<Vec<u8>> = records
            .iter()
            .map(|record| {
                if NAME_TYPES.contains(&record.ty()) {
                    record.clone().with_rdata(record.rdata().to_ascii_lowercase()).encode_rdata()
                } else {
                    record.encode_rdata()
                }
            })
            .collect::<Result<_, _>>()?;
        set.sort_unstable();
        set.dedup();
        let mut data = fields.clone();
        for item in set {
            data.extend_from_slice(&name);
            data.extend_from_slice(&first.ty().to_be_bytes());
            data.extend_from_slice(&first.class().to_be_bytes());
            data.extend_from_slice(&(first.ttl() as u32).to_be_bytes());
            data.extend_from_slice(&(item.len() as u16).to_be_bytes());
            data.extend_from_slice(&item);
        }

        let record = Record::new(first.name(), Record::TYPE_RRSIG).with_class(first.class()).with_ttl(first.ttl());
        Ok(Draft { record, fields, data })
    }

    /// What the key signs.
    pub(super) fn data(&self) -> &[u8] {
        &self.data
    }

    /// The record, with the two 32-byte integers DNSSEC uses as signature.
    pub(super) fn finish(mut self, signature: &[u8]) -> Record {
        self.fields.extend_from_slice(signature);
        self.record.with_rdata(bin2hex(&self.fields))
    }
}

fn now() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as u32)
}

/// The two 32-byte integers DNSSEC uses, from the DER encoding of KMSs:
/// `SEQUENCE { INTEGER r, INTEGER s }`. `None` when it is something else.
pub(super) fn from_der(der: &[u8]) -> Option<[u8; 64]> {
    let mut signature = [0; 64];
    // Every length is under 128, so it is one byte
    let mut rest = der.get(2..)?;
    for half in signature.chunks_mut(32) {
        let length = usize::from(*rest.get(1)?);
        let integer = rest.get(2..2 + length)?;
        let integer = &integer[integer.iter().take_while(|&&b| b == 0).count()..];
        half.get_mut(32usize.checked_sub(integer.len())?..)?.copy_from_slice(integer);
        rest = &rest[2 + length..];
    }
    Some(signature)
}
