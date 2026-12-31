//! [`Codec`]: how a cache value becomes the bytes an adapter stores.

use std::sync::Arc;

use bytes::Bytes;
use php_std::types::{Array, ArrayKey, Value};
use utopia_telemetry::Telemetry;

use crate::{Error, Result};

/// Turns a cache value into bytes and back.
///
/// Both directions fail on bad input: a value that cannot be encoded, or
/// bytes that are not a payload this codec wrote. Adapters treat a decode
/// failure as a miss. Implement it to store values in another format.
pub trait Codec: Send + Sync + 'static {
    /// The bytes stored for `value`.
    fn encode(&self, value: &Value) -> Result<Vec<u8>>;

    /// The value `bytes` hold.
    fn decode(&self, bytes: &[u8]) -> Result<Value>;

    /// The bytes stored for the [`Envelope`](crate::Envelope) record
    /// `['time' => $time, 'data' => $data]`.
    ///
    /// The default builds the record, copying `data`, and encodes it;
    /// override it to write the record around the borrowed data.
    fn encode_envelope(&self, time: i64, data: &Value) -> Result<Vec<u8>> {
        let mut record = Array::with_capacity(2);
        record.set(ArrayKey::from("time"), Value::Int(time));
        record.set(ArrayKey::from("data"), data.clone());
        self.encode(&Value::Array(record))
    }

    /// Hands the codec a telemetry backend for its own metrics. Adapters
    /// forward theirs here; the default ignores it.
    fn set_telemetry(&self, telemetry: Arc<dyn Telemetry>) {
        let _ = telemetry;
    }
}

/// [MessagePack](https://msgpack.org/) payloads behind a 4-byte header, for
/// a cache PHP and Rust share: the format both runtimes read natively (PECL
/// msgpack in PHP, [`php_std::msgpack`] here), laid out as the extension lays
/// out PHP values, so `{}` stays an object and `1.0` a float.
///
/// The header is `F5 'M'`, a marker (`0xF5` is never valid UTF-8, so never
/// text), the format version (1) and a flags byte. A payload of [`MessagePack::COMPRESS_FROM`]
/// bytes or more is zlib-compressed (level 1, as PHP's
/// `gzcompress($payload, 1)`) and flagged [`MessagePack::DEFLATED`]: MessagePack
/// repeats every key, so documents compress well.
///
/// Bytes without the header, of another version, with unknown flags, or that
/// inflate past [`MessagePack::MAX_INFLATED`] are a decode failure: a miss. A
/// value that packs past that limit is not encoded at all.
///
/// ```
/// use php_std::types::Value;
/// use utopia_cache::{Codec, MessagePack};
///
/// let bytes = MessagePack.encode(&Value::from("hello"))?;
/// assert_eq!(bytes, b"\xf5M\x01\x00\xa5hello");
/// assert_eq!(MessagePack.decode(&bytes)?, Value::from("hello"));
/// assert!(MessagePack.decode(br#"{"time":1}"#).is_err(), "not this codec's bytes");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\Cache\Codec\MessagePack;
///
/// $codec = new MessagePack();
/// echo bin2hex($codec->encode('hello')), "\n"; // f54d0100a568656c6c6f
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MessagePack;

impl MessagePack {
    /// The marker every payload starts with.
    pub const MARKER: [u8; 2] = [0xF5, b'M'];
    /// The format version, the header's third byte.
    pub const VERSION: u8 = 1;
    /// Flag: the payload after the header is zlib-compressed.
    pub const DEFLATED: u8 = 0x01;
    /// Payloads this long or longer are compressed.
    pub const COMPRESS_FROM: usize = 1024;
    /// The most a payload may hold: larger values are not encoded, and a
    /// compressed payload may not inflate past it.
    pub const MAX_INFLATED: u64 = 64 << 20;
}

impl Codec for MessagePack {
    fn encode(&self, value: &Value) -> Result<Vec<u8>> {
        let payload = php_std::msgpack::pack(value).map_err(|e| Error::Runtime(e.to_string()))?;
        if payload.len() as u64 > Self::MAX_INFLATED {
            // Readers refuse to inflate past the limit: never store what they cannot read.
            return Err(Error::Runtime("Value packs past the MessagePack payload limit.".into()));
        }
        let header = |flags| [Self::MARKER[0], Self::MARKER[1], Self::VERSION, flags];
        if payload.len() < Self::COMPRESS_FROM {
            return Ok([&header(0)[..], &payload].concat());
        }
        let mut out = flate2::write::ZlibEncoder::new(header(Self::DEFLATED).to_vec(), flate2::Compression::new(1));
        std::io::Write::write_all(&mut out, &payload).map_err(|e| Error::Runtime(e.to_string()))?;
        out.finish().map_err(|e| Error::Runtime(e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Value> {
        let flags = Self::flags(bytes)?;
        crate::decoded::decoded(bytes, |bytes| Self::unpack(bytes, flags))
    }

    fn set_telemetry(&self, telemetry: Arc<dyn Telemetry>) {
        crate::decoded::count_with(&telemetry);
    }
}

impl MessagePack {
    /// [`Codec::decode`] without the process-wide cache of decoded payloads,
    /// for a process that reads few entries once each (a worker), where
    /// keeping them decoded only grows its memory.
    pub fn decode_uncached(&self, bytes: &[u8]) -> Result<Value> {
        let flags = Self::flags(bytes)?;
        Self::unpack(&Bytes::copy_from_slice(bytes), flags)
    }

    /// The header's flags, or an error for bytes this codec did not write.
    fn flags(bytes: &[u8]) -> Result<u8> {
        let not_ours = || Error::Runtime("Value is not a MessagePack payload.".into());
        let [m0, m1, version, flags] = *bytes.first_chunk::<4>().ok_or_else(not_ours)?;
        if [m0, m1] != Self::MARKER || version != Self::VERSION || flags & !Self::DEFLATED != 0 {
            return Err(not_ours());
        }
        Ok(flags)
    }

    /// The value of a whole entry, header included, whose header is valid.
    fn unpack(bytes: &Bytes, flags: u8) -> Result<Value> {
        let body = bytes.slice(4..);
        let payload = if flags & Self::DEFLATED == 0 {
            body
        } else {
            let mut inflated = Vec::with_capacity(body.len() * 4);
            let reader = flate2::read::ZlibDecoder::new(&body[..]);
            std::io::Read::read_to_end(&mut std::io::Read::take(reader, Self::MAX_INFLATED + 1), &mut inflated)
                .map_err(|e| Error::Runtime(e.to_string()))?;
            if inflated.len() as u64 > Self::MAX_INFLATED {
                return Err(Error::Runtime("MessagePack payload inflates past its limit.".into()));
            }
            Bytes::from(inflated)
        };
        php_std::msgpack::unpack(&payload).map_err(|e| Error::Runtime(e.to_string()))
    }
}
