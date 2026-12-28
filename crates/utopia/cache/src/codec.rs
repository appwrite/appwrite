//! [`Codec`]: how a cache value becomes the bytes an adapter stores.

use std::sync::{Arc, OnceLock};

use bytes::Bytes;
use php_std::json::{self, Flags};
use php_std::types::{Array, ArrayKey, Value};
use utopia_telemetry::{Counter, Telemetry, Value as Attribute};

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
    /// override it to write the record around the borrowed data ([`Json`]
    /// does).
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

/// JSON, the format every adapter has always written.
///
/// Objects decode to associative arrays, except empty ones, which stay
/// objects so `{}` survives a round trip instead of becoming `[]`.
///
/// ```
/// use php_std::types::{Array, Value};
/// use utopia_cache::{Codec, Json};
///
/// let value = Value::Array(Array::from_entries([("time".into(), Value::Int(1)), ("data".into(), "x".into())], None));
/// assert_eq!(Json.encode(&value)?, br#"{"time":1,"data":"x"}"#);
/// assert_eq!(Json.decode(br#"{"time":1,"data":"x"}"#)?, value);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\Cache\Codec\Json;
///
/// $codec = new Json();
/// echo $codec->encode(['time' => 1, 'data' => 'x']), "\n"; // {"time":1,"data":"x"}
/// var_dump($codec->decode('{"time":1,"data":"x"}') === ['time' => 1, 'data' => 'x']); // bool(true)
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Json;

impl Codec for Json {
    fn encode(&self, value: &Value) -> Result<Vec<u8>> {
        json::encode(value, Flags::THROW_ON_ERROR, json::DEFAULT_DEPTH)
            .map(String::into_bytes)
            .map_err(|e| Error::Json(e.message().to_owned()))
    }

    /// `{"time":<time>,"data":<data>}`: `json_encode()` of the record,
    /// written around the encoded data. The data sits one level down, so it
    /// is encoded with one level less of depth, failing exactly where the
    /// record would.
    fn encode_envelope(&self, time: i64, data: &Value) -> Result<Vec<u8>> {
        let data = json::encode(data, Flags::THROW_ON_ERROR, json::DEFAULT_DEPTH - 1)
            .map_err(|e| Error::Json(e.message().to_owned()))?;
        let mut out = Vec::with_capacity(data.len() + 40);
        out.extend_from_slice(b"{\"time\":");
        out.extend_from_slice(time.to_string().as_bytes());
        out.extend_from_slice(b",\"data\":");
        out.extend_from_slice(data.as_bytes());
        out.push(b'}');
        Ok(out)
    }

    fn decode(&self, bytes: &[u8]) -> Result<Value> {
        let flags = Flags::THROW_ON_ERROR;
        let map = |e: json::Error| Error::Json(e.message().to_owned());
        // Only text holding an empty object (`{`, blanks, `}`) needs the
        // object-preserving decode; everything else decodes as arrays at once.
        if !has_empty_object(bytes) {
            return json::decode(bytes, Some(true), json::DEFAULT_DEPTH, flags).map_err(map);
        }
        json::decode(bytes, Some(false), json::DEFAULT_DEPTH, flags).map(associative).map_err(map)
    }
}

/// No empty object (`{`, blanks, `}`) anywhere in the text, so the plain array
/// decode keeps every value.
///
/// PHP: `preg_match('/\{\s*\}/', $text) === 0`, scanned natively: `\s`
/// without `/u` is space, `\t`, `\n`, `\v`, `\f` and `\r`.
fn has_empty_object(text: &[u8]) -> bool {
    text.iter().enumerate().any(|(i, &b)| {
        b == b'{'
            && text[i + 1..].iter().find(|c| !matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')) == Some(&b'}')
    })
}

/// Objects with properties become arrays (their names normalised to array
/// keys, as `get_object_vars` does); empty objects stay objects.
fn associative(value: Value) -> Value {
    match value {
        Value::Object(properties) if properties.is_empty() => Value::Object(properties),
        Value::Object(properties) => Value::Array(
            properties
                .into_iter()
                .map(|(k, v)| {
                    let key = match k {
                        ArrayKey::Str(s) => ArrayKey::normalize(s),
                        int => int,
                    };
                    (key, associative(v))
                })
                .collect::<Array>(),
        ),
        Value::Array(items) => {
            let next = items.next_index();
            Value::Array(Array::from_entries(items.into_iter().map(|(k, v)| (k, associative(v))), next))
        }
        other => other,
    }
}

/// Binary igbinary payloads: smaller and faster than JSON, and a lossless
/// round trip for every value, including empty objects.
///
/// Payloads are not JSON, so switching an existing cache to this codec turns
/// its stored entries into misses until they are rewritten.
///
/// ```
/// use php_std::types::Value;
/// use utopia_cache::{Codec, Igbinary};
///
/// let bytes = Igbinary.encode(&Value::from("hello"))?;
/// assert_eq!(Igbinary.decode(&bytes)?, Value::from("hello"));
/// assert!(Igbinary.decode(b"").is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\Cache\Codec\Igbinary;
///
/// $codec = new Igbinary();
/// echo $codec->decode($codec->encode('hello')), "\n"; // hello
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Igbinary;

impl Codec for Igbinary {
    fn encode(&self, value: &Value) -> Result<Vec<u8>> {
        Ok(php_std::igbinary::serialize(value))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Value> {
        if bytes.is_empty() {
            return Err(Error::Runtime("Value is not an igbinary payload.".into()));
        }
        crate::decoded::decoded(bytes, |bytes| {
            php_std::igbinary::unserialize(bytes).map_err(|e| Error::Runtime(e.to_string()))
        })
    }
}

/// [MessagePack](https://msgpack.org/) payloads behind a 4-byte header, for
/// a cache PHP and Rust share: the format both runtimes read natively (PECL
/// msgpack in PHP, [`php_std::msgpack`] here), laid out as the extension lays
/// out PHP values, so `{}` stays an object and `1.0` a float.
///
/// The header is `F5 'M'`, a marker no other codec starts with (`0xF5` is
/// never valid UTF-8, so never JSON; igbinary starts with `00`), the format
/// version (1) and a flags byte. A payload of [`MessagePack::COMPRESS_FROM`]
/// bytes or more is zlib-compressed (level 1, as PHP's
/// `gzcompress($payload, 1)`) and flagged [`MessagePack::DEFLATED`]: MessagePack
/// repeats every key, which igbinary does not, so documents are 2.5 to 5 times
/// larger uncompressed and a third to a sixth of igbinary's size compressed.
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
/// assert!(MessagePack.decode(b"\0\0\0\x02\x11\x05hello").is_err(), "igbinary is not MessagePack");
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

/// A codec chosen at run time, for configuration-driven setups.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AnyCodec {
    /// [`Json`].
    #[default]
    Json,
    /// [`Igbinary`].
    Igbinary,
    /// [`MessagePack`].
    MessagePack,
}

impl AnyCodec {
    /// The writer `_APP_CACHE_CODEC` names, as Cloud PHP's `Cloud\Cache::codec()`
    /// reads it: igbinary when empty. Any other name is an error, so a process
    /// stops at startup rather than leave the runtimes writing different formats
    /// unnoticed.
    ///
    /// ```
    /// use utopia_cache::AnyCodec;
    ///
    /// assert_eq!(AnyCodec::named(""), Ok(AnyCodec::Igbinary));
    /// assert_eq!(AnyCodec::named(" MsgPack "), Ok(AnyCodec::MessagePack));
    /// assert!(AnyCodec::named("protobuf").is_err());
    /// ```
    pub fn named(name: &str) -> std::result::Result<Self, String> {
        match name.trim().to_ascii_lowercase().as_str() {
            "" | "igbinary" => Ok(AnyCodec::Igbinary),
            "json" => Ok(AnyCodec::Json),
            "msgpack" => Ok(AnyCodec::MessagePack),
            other => Err(format!("Unknown _APP_CACHE_CODEC '{other}'; allowed: json, igbinary, msgpack.")),
        }
    }
}

impl Codec for AnyCodec {
    fn encode(&self, value: &Value) -> Result<Vec<u8>> {
        match self {
            AnyCodec::Json => Json.encode(value),
            AnyCodec::Igbinary => Igbinary.encode(value),
            AnyCodec::MessagePack => MessagePack.encode(value),
        }
    }

    fn decode(&self, bytes: &[u8]) -> Result<Value> {
        match self {
            AnyCodec::Json => Json.decode(bytes),
            AnyCodec::Igbinary => Igbinary.decode(bytes),
            AnyCodec::MessagePack => MessagePack.decode(bytes),
        }
    }

    fn encode_envelope(&self, time: i64, data: &Value) -> Result<Vec<u8>> {
        match self {
            AnyCodec::Json => Json.encode_envelope(time, data),
            AnyCodec::Igbinary => Igbinary.encode_envelope(time, data),
            AnyCodec::MessagePack => MessagePack.encode_envelope(time, data),
        }
    }
}

/// Reads every format, writes one: the reader of a cache whose writer may
/// change (`Utopia\Cache\Codec\Compat`).
///
/// Switching a busy cache's codec outright turns every entry into a miss at
/// once. Reading all formats lets the writer change while entries written
/// before it are still served until their TTL. The reader is picked from the
/// leading bytes, as PHP picks it: igbinary's header (`00 00 00 02`), then
/// MessagePack's marker (`F5 'M'`), then JSON. Any other leading NUL is an
/// igbinary version this build cannot read: a decode failure, so a miss.
///
/// With telemetry ([`Codec::set_telemetry`]), each decode is counted on
/// `cache.decode` by `format` (`igbinary`, `msgpack`, `json`, `unsupported`), and each payload
/// on `cache.decoded` by whether it was kept decoded (`hit`, `miss`, `uncached`). Both counters
/// are temporary, while the cache moves off igbinary.
///
/// ```
/// use php_std::types::Value;
/// use utopia_cache::{AnyCodec, Codec, Compat, Igbinary, Json, MessagePack};
///
/// let compat = Compat::new(AnyCodec::Igbinary);
/// let value = Value::from("hello");
/// assert_eq!(compat.encode(&value)?, Igbinary.encode(&value)?);
/// for bytes in [Igbinary.encode(&value)?, MessagePack.encode(&value)?, Json.encode(&value)?] {
///     assert_eq!(compat.decode(&bytes)?, value);
/// }
/// assert!(compat.decode(b"\0\0\0\x09anything").is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\Cache\Codec\Compat;
/// use Utopia\Cache\Codec\Igbinary;
///
/// $compat = new Compat(new Igbinary());
/// ```
#[derive(Debug, Default)]
pub struct Compat {
    writer: AnyCodec,
    decodes: OnceLock<Counter>,
}

impl Compat {
    /// igbinary's header: a NUL byte and the format version, currently 2.
    pub const IGBINARY_MAGIC: [u8; 4] = [0, 0, 0, 2];

    /// Reads every format, writes with `writer`.
    pub const fn new(writer: AnyCodec) -> Self {
        Compat { writer, decodes: OnceLock::new() }
    }

    /// The codec it writes with.
    pub const fn writer(&self) -> AnyCodec {
        self.writer
    }

    /// The format `bytes` lead with: `igbinary`, `msgpack`, `json`, or
    /// `unsupported` for a NUL-led payload that is not igbinary version 2.
    pub fn format(bytes: &[u8]) -> &'static str {
        if bytes.starts_with(&Self::IGBINARY_MAGIC) {
            "igbinary"
        } else if bytes.starts_with(&MessagePack::MARKER) {
            "msgpack"
        } else if bytes.first() == Some(&0) {
            "unsupported"
        } else {
            "json"
        }
    }
}

impl Codec for Compat {
    fn encode(&self, value: &Value) -> Result<Vec<u8>> {
        self.writer.encode(value)
    }

    fn decode(&self, bytes: &[u8]) -> Result<Value> {
        let format = Self::format(bytes);
        if let Some(decodes) = self.decodes.get() {
            decodes.add(1, &[("format", Attribute::from(format))]);
        }
        match format {
            "igbinary" => Igbinary.decode(bytes),
            "msgpack" => MessagePack.decode(bytes),
            "json" => Json.decode(bytes),
            _ => Err(Error::Runtime("Value carries an unsupported igbinary format version.".into())),
        }
    }

    fn encode_envelope(&self, time: i64, data: &Value) -> Result<Vec<u8>> {
        self.writer.encode_envelope(time, data)
    }

    /// The first backend wins: the counters are made once.
    fn set_telemetry(&self, telemetry: Arc<dyn Telemetry>) {
        crate::decoded::count_with(&telemetry);
        let _ = self.decodes.get_or_init(|| {
            telemetry.counter("cache.decode", Some("{decode}"), Some("Cache entries decoded, by format."))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The record `encode_envelope` writes is the one `encode` writes.
    #[test]
    fn json_envelopes_match_the_record() {
        let nested =
            |depth: usize| (1..depth).fold(Value::Array(Array::new()), |v, _| Value::Array(Array::from_list(vec![v])));
        let values = [
            Value::from("x"),
            Value::Str(b"\xff".as_slice().into()),
            Value::Array(Array::from_entries(
                [("a/b".into(), Value::Float(0.1)), (ArrayKey::Int(3), Value::Null)],
                None,
            )),
            Value::Array(Array::from_list(vec![Value::Object(Array::new()), Value::Float(f64::NAN)])),
            nested(510),
            nested(511),
            nested(512),
        ];
        for value in values {
            for time in [0, -5, 1_700_000_000, i64::MAX] {
                let mut record = Array::with_capacity(2);
                record.set(ArrayKey::from("time"), Value::Int(time));
                record.set(ArrayKey::from("data"), value.clone());
                let expected = Json.encode(&Value::Array(record)).map_err(|e| e.to_string());
                assert_eq!(Json.encode_envelope(time, &value).map_err(|e| e.to_string()), expected);
            }
        }
    }

    #[test]
    fn detects_empty_objects() {
        assert!(has_empty_object(b"{}"));
        assert!(has_empty_object(b"[1,{ \n}]"));
        assert!(!has_empty_object(b"{\"a\":1}"));
        assert!(!has_empty_object(b"{"));
    }
}
