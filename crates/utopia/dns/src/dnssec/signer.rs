//! Answers from a zone, signed as they are made.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use php_std::encoding::bin2hex;

use super::Key;
use crate::Error;
use crate::message::{Edns, Message, RCODE_FORMERR, RCODE_NOERROR, RCODE_NXDOMAIN, Record, domain};
use crate::zone::{self, Zone};

/// Signatures start in the past and outlive the answer, so resolvers with a
/// wrong clock accept them.
const INCEPTION_OFFSET: u32 = 3600;
const VALIDITY: u32 = 172_800;

/// Types whose record data holds names, signed in lower case (RFC 4034
/// section 6.2, RFC 6840 section 5.1).
const NAME_TYPES: [u16; 6] =
    [Record::TYPE_NS, Record::TYPE_CNAME, Record::TYPE_SOA, Record::TYPE_PTR, Record::TYPE_MX, Record::TYPE_SRV];

/// Answers queries for a zone like [`zone::lookup`], signing each answer as
/// it is made for clients that ask for signatures.
///
/// What a zone does not have is proven with compact denial (RFC 9824): an
/// `NSEC` record for just the name asked, listing the types it has. The
/// types come from the records the zone answers that name with, so a proof
/// never denies a type the next query would find.
///
/// PHP: `Utopia\DNS\DNSSEC\Signer`.
#[derive(Debug)]
pub struct Signer {
    /// The first signs the zone's records. All are published.
    keys: Vec<Key>,
    ttl: i64,
}

impl Signer {
    /// A signer that signs with `key`.
    ///
    /// PHP: `new Signer($key, [$key])`.
    pub fn new(key: Key) -> Signer {
        Signer { keys: vec![key], ttl: 3600 }
    }

    /// Publishes `key` too, without signing records with it. A key is
    /// published before it signs, and after it stops, while resolvers may
    /// hold the other.
    ///
    /// PHP: the other keys of `$published`.
    pub fn with_published(mut self, key: Key) -> Signer {
        self.keys.push(key);
        self
    }

    /// How long resolvers may keep the published keys, in seconds (an hour
    /// unless set).
    ///
    /// PHP: `$ttl`.
    pub fn with_ttl(mut self, ttl: i64) -> Signer {
        self.ttl = ttl;
        self
    }

    /// Answers `query` from `zone`.
    ///
    /// PHP: `lookup()`.
    pub fn lookup(&self, query: &Message, zone: &Zone) -> Result<Message, Error> {
        let Some(question) = query.questions().first() else {
            return zone::lookup(query, zone);
        };
        let (name, ty) = (question.name(), question.ty);
        let signed = Edns::from_message(query).is_some_and(|edns| edns.dnssec);

        // NXNAME only marks a missing name in a proof, and can't be asked for (RFC 9824 section 3.5)
        if ty == Record::TYPE_NXNAME {
            return Message::response(query.header(), RCODE_FORMERR).questions(query.questions().to_vec()).build();
        }

        if ty == Record::TYPE_DNSKEY && name == zone.name() {
            let mut answers: Vec<Record> = self.keys.iter().map(|key| key.to_record(zone.name(), self.ttl)).collect();
            if signed {
                let signatures: Vec<Record> =
                    self.keys.iter().map(|key| signature(&answers, key, zone)).collect::<Result<_, _>>()?;
                answers.extend(signatures);
            }
            return answer(query, answers);
        }

        let response = zone::lookup(query, zone)?;
        if !signed {
            return Ok(response);
        }

        if !response.header().authoritative {
            // A referral carries the delegation's DS records, or proves there are none. Its NS records are not ours to sign.
            let delegation = response.authority()[0].name();
            let mut set: Vec<Record> = zone
                .records()
                .iter()
                .filter(|r| r.name() == delegation && r.ty() == Record::TYPE_DS)
                .cloned()
                .collect();
            if set.is_empty() {
                set.push(proof(delegation, vec![Record::TYPE_NS], zone)?);
            }
            let mut authority = response.authority().to_vec();
            authority.extend(self.sign(set, zone)?);
            return Message::response(query.header(), response.header().response_code)
                .questions(query.questions().to_vec())
                .authority(authority)
                .additional(response.additional().to_vec())
                .build();
        }

        if !response.answers().is_empty() && ty != Record::TYPE_NSEC {
            return answer(query, self.sign(response.answers().to_vec(), zone)?);
        }

        let mut records = zone::records(name, zone);
        if zone.delegation(name).is_some() {
            // The rest of a delegated name belongs to its own nameservers
            records.retain(|r| r.ty() == Record::TYPE_NS || r.ty() == Record::TYPE_DS);
        }

        let mut types: Vec<u16> = records.iter().map(|r| r.ty()).collect();
        if name == zone.name() {
            types.extend([Record::TYPE_SOA, Record::TYPE_DNSKEY]);
        }
        if response.header().response_code == RCODE_NXDOMAIN {
            types = vec![Record::TYPE_NXNAME];
        }
        let proof = proof(name, types, zone)?;

        if response.header().response_code == RCODE_NOERROR {
            if ty == Record::TYPE_NSEC {
                return answer(query, self.sign(vec![proof], zone)?);
            }

            // The proof lists signatures, and "any" type exists, so neither can be answered with nothing.
            // One set of records is enough (RFC 8482).
            if ty == Record::TYPE_RRSIG || ty == Record::TYPE_ANY {
                let set = match records.first() {
                    Some(first) => {
                        records.iter().filter(|r| r.ty() == first.ty()).map(|&r| r.clone().with_name(name)).collect()
                    }
                    None => vec![proof],
                };
                let mut set = self.sign(set, zone)?;
                if ty == Record::TYPE_RRSIG {
                    set.drain(..set.len() - 1);
                }
                return answer(query, set);
            }
        }

        // Always NOERROR: the proof says whether the name exists (RFC 9824 section 3.1)
        let mut authority = self.sign(vec![zone.soa().clone().with_ttl(negative_ttl(zone))], zone)?;
        authority.extend(self.sign(vec![proof], zone)?);
        Message::response(query.header(), RCODE_NOERROR)
            .questions(query.questions().to_vec())
            .authority(authority)
            .authoritative(true)
            .build()
    }

    /// The records, which share a name and type, followed by their signature.
    fn sign(&self, records: Vec<Record>, zone: &Zone) -> Result<Vec<Record>, Error> {
        // One signature covers one TTL, so the records share the lowest (RFC 2181 section 5.2)
        let ttl = records.iter().map(Record::ttl).min().unwrap_or(0);
        let mut records: Vec<Record> = records.into_iter().map(|r| r.with_ttl(ttl)).collect();
        records.push(signature(&records, &self.keys[0], zone)?);
        Ok(records)
    }
}

fn answer(query: &Message, answers: Vec<Record>) -> Result<Message, Error> {
    Message::response(query.header(), RCODE_NOERROR)
        .questions(query.questions().to_vec())
        .answers(answers)
        .authoritative(true)
        .build()
}

/// `RRSIG` record over a set of records (RFC 4034 section 3).
fn signature(records: &[Record], key: &Key, zone: &Zone) -> Result<Record, Error> {
    let first = &records[0];
    let name = domain::encode(first.name())?;
    // The root and a leading wildcard label are not counted
    let labels = first.name().split(|&b| b == b'.').skip_while(|label| label.is_empty() || *label == b"*").count();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as u32);

    let mut data = first.ty().to_be_bytes().to_vec();
    data.extend_from_slice(&[Key::ALGORITHM, labels as u8]);
    for number in [first.ttl() as u32, now.wrapping_add(VALIDITY), now.wrapping_sub(INCEPTION_OFFSET)] {
        data.extend_from_slice(&number.to_be_bytes());
    }
    data.extend_from_slice(&key.tag().to_be_bytes());
    data.extend_from_slice(&domain::encode(zone.name())?);
    let mut rdata = data.clone();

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
    for item in set {
        data.extend_from_slice(&name);
        data.extend_from_slice(&first.ty().to_be_bytes());
        data.extend_from_slice(&first.class().to_be_bytes());
        data.extend_from_slice(&(first.ttl() as u32).to_be_bytes());
        data.extend_from_slice(&(item.len() as u16).to_be_bytes());
        data.extend_from_slice(&item);
    }

    rdata.extend(key.sign(&data)?);
    Ok(Record::new(first.name(), Record::TYPE_RRSIG)
        .with_class(first.class())
        .with_ttl(first.ttl())
        .with_rdata(bin2hex(&rdata)))
}

/// `NSEC` record listing the types a name has.
fn proof(name: &[u8], mut types: Vec<u16>, zone: &Zone) -> Result<Record, Error> {
    let encoded = domain::encode(name)?;

    // The next name is the first possible one after this name. At a delegation, that would deny
    // names that exist below it, so it is the first one after those (RFC 9824 section 3.4).
    let delegated = name != zone.name() && types.contains(&Record::TYPE_NS);
    let length = usize::from(encoded[0]);
    let mut next = Vec::with_capacity(encoded.len() + 2);
    if delegated {
        next.push(encoded[0] + 1);
        next.extend_from_slice(&encoded[1..=length]);
        next.push(0);
        next.extend_from_slice(&encoded[length + 1..]);
    } else {
        next.extend_from_slice(&[1, 0]);
        next.extend_from_slice(&encoded);
    }

    // No room for another byte: the next label of the same length
    if next.len() > domain::MAX_DOMAIN_NAME_LEN || (delegated && length == domain::MAX_LABEL_LEN) {
        next = encoded;
        next[length] = next[length].wrapping_add(1);
    }

    types.extend([Record::TYPE_RRSIG, Record::TYPE_NSEC]);
    next.extend(bitmap(&types));
    Ok(Record::new(name, Record::TYPE_NSEC).with_ttl(negative_ttl(zone)).with_rdata(bin2hex(&next)))
}

/// How long resolvers keep an answer that something is missing: the lower of
/// the `SOA`'s TTL and minimum (RFC 9077).
fn negative_ttl(zone: &Zone) -> i64 {
    let ttl = zone.soa().ttl();
    let rdata = String::from_utf8_lossy(zone.soa().rdata());
    let minimum = rdata.split_whitespace().nth(6).map_or(ttl, |field| php_std::format::str_to_int(field.as_bytes()));
    ttl.min(minimum)
}

/// Types as an `NSEC` type bitmap (RFC 4034 section 4.1.2).
fn bitmap(types: &[u16]) -> Vec<u8> {
    let mut windows: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    for ty in types {
        let [window, low] = ty.to_be_bytes();
        let bits = windows.entry(window).or_default();
        let byte = usize::from(low >> 3);
        if bits.len() <= byte {
            bits.resize(byte + 1, 0);
        }
        bits[byte] |= 0x80 >> (low & 7);
    }
    windows.into_iter().flat_map(|(window, bits)| [vec![window, bits.len() as u8], bits].concat()).collect()
}
