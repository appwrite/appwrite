//! [`MessagePack`] against the entries PHP writes (`fixtures/msgpack/codec.json`, from
//! `codec.php`: PECL msgpack 3.0.1 and zlib, as `Codec\MessagePack` builds them). Each entry
//! decodes to its value; each value encodes to the same entry below the compression threshold,
//! and above it to an equivalent one (zlib and Rust's deflate choose different bytes) that
//! decodes the same.

use bytes::Bytes;
use php_std::igbinary;
use php_std::types::{ArrayKey, Value};
use utopia_cache::{Codec, Envelope, Igbinary, Json, MessagePack};

fn hex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn cases() -> Vec<(String, Value, Vec<u8>)> {
    let text = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/msgpack/codec.json")).unwrap();
    let json = php_std::json::decode(&text, Some(true), 512, php_std::json::Flags::NONE).unwrap();
    let field = |case: &Value, name: &str| match case {
        Value::Array(case) => match case.get(&ArrayKey::from(name)) {
            Some(Value::Str(s)) => s.as_str().unwrap().to_owned(),
            other => panic!("{name}: {other:?}"),
        },
        other => panic!("case: {other:?}"),
    };
    let Value::Array(json) = json else { panic!("fixture") };
    let Some(Value::Array(cases)) = json.get(&ArrayKey::from("cases")) else { panic!("cases") };
    cases
        .values()
        .map(|case| {
            let value = igbinary::unserialize(&Bytes::from(hex(&field(case, "igbinary")))).unwrap();
            (field(case, "name"), value, hex(&field(case, "entry")))
        })
        .collect()
}

/// The same value, types, key kinds and order included.
fn same(a: &Value, b: &Value) -> bool {
    igbinary::serialize(a) == igbinary::serialize(b)
}

#[test]
fn reads_and_writes_php_s_entries() {
    let cases = cases();
    assert!(cases.iter().any(|(_, _, entry)| entry[3] == MessagePack::DEFLATED), "a compressed case");
    for (name, value, php) in cases {
        assert!(same(&MessagePack.decode(&php).unwrap(), &value), "{name}: decode");
        let ours = MessagePack.encode(&value).unwrap();
        assert_eq!(ours[..4], php[..4], "{name}: header");
        if php[3] == 0 {
            assert_eq!(ours, php, "{name}: bytes");
        } else {
            assert!(same(&MessagePack.decode(&ours).unwrap(), &value), "{name}: round trip");
        }
    }
}

/// Another codec's bytes, another version, unknown flags or a payload that is not
/// MessagePack: a decode failure, which adapters treat as a miss. And the other codecs
/// refuse MessagePack's bytes, so readers can tell the formats apart by their first bytes.
#[test]
fn tells_formats_apart() {
    let value = Value::from("hello");
    let ours = MessagePack.encode(&value).unwrap();
    for (bytes, why) in [
        (Igbinary.encode(&value).unwrap(), "igbinary"),
        (Json.encode(&value).unwrap(), "json"),
        (b"\xf5M\x02\x00\xa5hello".to_vec(), "version 2"),
        (b"\xf5M\x01\x02\xa5hello".to_vec(), "unknown flag"),
        (b"\xf5M\x01\x01\xa5hello".to_vec(), "flagged deflated, but not"),
        (b"\xf5M\x01\x00\x92\x01".to_vec(), "truncated"),
        (b"\xf5M\x01".to_vec(), "header only"),
        (b"\xf5M\x01\x00\xa5hellojunk".to_vec(), "trailing bytes"),
    ] {
        assert!(MessagePack.decode(&bytes).is_err(), "{why}");
    }
    assert!(Igbinary.decode(&ours).is_err());
    assert!(Json.decode(&ours).is_err());
}

/// The envelope the Redis adapters store round-trips through it.
#[test]
fn carries_the_envelope() {
    let envelope = Envelope::new(MessagePack);
    let stored = envelope.encode(&Value::from("hello"), 1_700_000_000).unwrap();
    assert_eq!(&stored[..2], MessagePack::MARKER);
    assert_eq!(envelope.decode(&stored, 60, 1_700_000_059), Some(Value::from("hello")));
    assert_eq!(envelope.decode(&stored, 60, 1_700_000_060), None);
}

/// A compressed payload that would inflate past the limit is refused, not inflated.
#[test]
fn refuses_a_deflate_bomb() {
    let zeros = vec![0u8; (MessagePack::MAX_INFLATED + 1) as usize];
    let mut out = flate2::write::ZlibEncoder::new(b"\xf5M\x01\x01".to_vec(), flate2::Compression::best());
    std::io::Write::write_all(&mut out, &zeros).unwrap();
    let bomb = out.finish().unwrap();
    assert!(bomb.len() < 1 << 20);
    assert!(MessagePack.decode(&bomb).is_err());
    // And what it would refuse to read, it does not write.
    let huge: Value = Value::Str(php_std::types::Str::from(vec![b'a'; MessagePack::MAX_INFLATED as usize]));
    assert!(MessagePack.encode(&huge).is_err());
}
