//! Zones: the records a server is authoritative for, looking names up in
//! them, zone files, and reading a zone from its nameservers.

mod file;
mod reader;
mod resolver;

pub use file::{export, export_at, import};
pub use reader::Reader;
pub use resolver::{lookup, lookup_with, records};

use php_std::Str;

use crate::Error;
use crate::message::Record;

/// An administrative unit: the records of a domain and its subdomains, and
/// the `SOA` record that heads it.
///
/// PHP: `Utopia\DNS\Zone`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    name: Str,
    records: Vec<Record>,
    soa: Record,
}

impl Zone {
    /// A zone named `name` (lower-cased; `.` is the root).
    ///
    /// Identical records (same name, type, class, data, priority, weight and
    /// port) are kept once, with the lowest TTL among them.
    ///
    /// Fails with [`Error::InvalidArgument`] when `soa` is not an `SOA`
    /// record named like the zone, or a record is an `SOA` or lies outside
    /// the zone.
    ///
    /// PHP: `new Zone($name, $records, $soa)`.
    pub fn new(name: impl AsRef<[u8]>, records: Vec<Record>, soa: Record) -> Result<Zone, Error> {
        if soa.ty() != Record::TYPE_SOA {
            return Err(Error::invalid("SOA parameter must be a Record with TYPE_SOA"));
        }
        let name = Str::from(name.as_ref().to_ascii_lowercase());
        if soa.name() != &*name {
            let mut message = b"SOA record name must match zone name: expected '".to_vec();
            message.extend_from_slice(&name);
            message.extend_from_slice(b"', got '");
            message.extend_from_slice(soa.name());
            message.push(b'\'');
            return Err(Error::InvalidArgument(message));
        }
        let root = &*name == b".";
        let mut unique: Vec<Record> = Vec::with_capacity(records.len());
        let mut positions: std::collections::HashMap<Vec<u8>, usize> = std::collections::HashMap::new();
        for record in records {
            if record.ty() == Record::TYPE_SOA {
                return Err(Error::invalid("SOA records should be passed as the $soa parameter, not in $records"));
            }
            if !root && !in_zone(record.name(), &name) {
                let mut message = b"Record name '".to_vec();
                message.extend_from_slice(record.name());
                message.extend_from_slice(b"' does not belong to zone '");
                message.extend_from_slice(&name);
                message.push(b'\'');
                return Err(Error::InvalidArgument(message));
            }

            // Keep one copy of identical records (RFC 2181 section 5): the one
            // with the lowest TTL (section 5.2), where the first copy was. An
            // unset priority, weight or port is encoded as 0, so it is 0 here.
            let mut key = record.name().to_vec();
            for part in [
                record.ty().to_string().as_bytes(),
                record.class().to_string().as_bytes(),
                record.rdata(),
                record.priority().unwrap_or(0).to_string().as_bytes(),
                record.weight().unwrap_or(0).to_string().as_bytes(),
                record.port().unwrap_or(0).to_string().as_bytes(),
            ] {
                key.push(0);
                key.extend_from_slice(part);
            }
            match positions.get(&key) {
                Some(&at) => {
                    if record.ttl() < unique[at].ttl() {
                        unique[at] = record;
                    }
                }
                None => {
                    positions.insert(key, unique.len());
                    unique.push(record);
                }
            }
        }
        Ok(Zone { name, records: unique, soa })
    }

    /// The zone name, lower case.
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// The records (without the `SOA`).
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// The `SOA` record.
    pub fn soa(&self) -> &Record {
        &self.soa
    }

    /// Whether the zone answers for `name` itself: it is not at or below a
    /// delegation.
    ///
    /// PHP: `isAuthoritative()`.
    pub fn is_authoritative(&self, name: &[u8]) -> bool {
        self.delegation(name).is_none()
    }

    /// The name at or above `name` whose `NS` records hand it to other
    /// nameservers, or `None` when this zone answers for it. A delegation
    /// hides everything below it, so the one nearest the apex wins.
    ///
    /// PHP: `delegation()`.
    pub fn delegation(&self, name: &[u8]) -> Option<&[u8]> {
        self.records
            .iter()
            // NS records at the apex name this zone's own nameservers
            .filter(|r| r.ty() == Record::TYPE_NS && r.name() != &*self.name && in_zone(name, r.name()))
            .map(Record::name)
            .min_by_key(|owner| owner.len())
    }

    /// Whether `name` exists: it has records, or a name below it does (RFC
    /// 8020). The apex always exists.
    ///
    /// PHP: `exists()`.
    pub fn exists(&self, name: &[u8]) -> bool {
        name == &*self.name || self.records.iter().any(|r| in_zone(r.name(), name))
    }
}

/// `name` is the zone or ends with `.zone`.
fn in_zone(name: &[u8], zone: &[u8]) -> bool {
    name == zone || (name.len() > zone.len() && name.ends_with(zone) && name[name.len() - zone.len() - 1] == b'.')
}
