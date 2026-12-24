//! EDNS(0) (RFC 6891): what a message carries in its `OPT` record.

use super::{MAX_EDNS_SIZE, Message, Record};

/// The EDNS(0) options of a message, carried by an `OPT` record in its
/// additional section.
///
/// PHP: `Utopia\DNS\Message\Edns`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edns {
    /// The largest UDP message the sender can receive.
    pub size: u16,
    /// `DO`: whether the sender wants DNSSEC records.
    pub dnssec: bool,
    /// The EDNS version ([`Edns::VERSION`]).
    pub version: u8,
    /// The high bits of a response code above 15.
    pub extended_response_code: u8,
}

impl Default for Edns {
    fn default() -> Edns {
        Edns { size: MAX_EDNS_SIZE as u16, dnssec: false, version: Edns::VERSION, extended_response_code: 0 }
    }
}

impl Edns {
    /// The only version there is.
    pub const VERSION: u8 = 0;

    const DNSSEC_OK: u16 = 0x8000;

    /// The options `message` carries, if it uses EDNS.
    ///
    /// PHP: `Edns::fromMessage()`.
    pub fn from_message(message: &Message) -> Option<Edns> {
        let record = message.additional().iter().find(|r| r.ty() == Record::TYPE_OPT)?;
        // An OPT record's class is the sender's size, and its TTL the version and flags
        let [extended_response_code, version, high, low] = (record.ttl() as u32).to_be_bytes();
        Some(Edns {
            size: record.class(),
            dnssec: u16::from_be_bytes([high, low]) & Self::DNSSEC_OK != 0,
            version,
            extended_response_code,
        })
    }

    /// The `OPT` record carrying these options.
    ///
    /// PHP: `toRecord()`.
    pub fn to_record(&self) -> Record {
        let [high, low] = if self.dnssec { Self::DNSSEC_OK.to_be_bytes() } else { [0, 0] };
        let ttl = u32::from_be_bytes([self.extended_response_code, self.version, high, low]);
        Record::new("", Record::TYPE_OPT).with_class(self.size).with_ttl(i64::from(ttl))
    }
}
