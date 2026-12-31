//! `msgpack_pack` and `msgpack_unpack` against PECL msgpack 3.0.1 (PHP 8.5, default ini):
//! `fixtures/msgpack/cases.json`, written by `cases.php`, holds each value as `serialize()` text
//! (which carries every PHP type exactly) and as the bytes the extension packs it to. Packing the
//! value must give those bytes, and unpacking them must give the value back.

use bytes::Bytes;
use php_std::types::Value;
use php_std::{msgpack, serialize};

fn hex(text: &str) -> Bytes {
    Bytes::from(
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect::<Vec<u8>>(),
    )
}

fn decoded(text: &[u8]) -> Value {
    serialize::unserialize(text, &Default::default()).unwrap().value
}

fn cases() -> Vec<(String, Value, Bytes)> {
    let text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/msgpack/cases.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let value = decoded(&hex(case["serialize"].as_str().unwrap()));
            (case["name"].as_str().unwrap().to_owned(), value, hex(case["msgpack"].as_str().unwrap()))
        })
        .collect()
}

#[test]
fn packs_as_the_extension_does() {
    for (name, value, php) in cases() {
        assert_eq!(msgpack::pack(&value).unwrap(), php, "{name}");
    }
}

#[test]
fn unpacks_what_the_extension_packs() {
    for (name, value, php) in cases() {
        let unpacked = msgpack::unpack(&php).unwrap();
        // Same value, and the same `serialize()` text: types, key kinds and order included
        // (`-0.0 == 0.0` and NaN aside, `==` would miss a float sign).
        assert_eq!(serialize::serialize(&unpacked), serialize::serialize(&value), "{name}");
    }
}

/// Bytes that are not one value are refused, never misread, and no length reserves
/// more than the input holds.
#[test]
fn refuses_what_is_not_a_value() {
    for (bytes, why) in [
        (&b""[..], "empty"),
        (b"\x92\x01", "truncated list"),
        (b"\xc0\xc0", "trailing bytes"),
        (b"\xc1", "never-used marker"),
        (b"\xdd\xff\xff\xff\xff", "a list longer than the input"),
        (b"\xdf\xff\xff\xff\xff", "a map longer than the input"),
        (b"\xdb\xff\xff\xff\xff", "a string longer than the input"),
        (b"\x81\xc0\xa3Foo", "another class"),
        (b"\x81\x92\x01\x02\x01", "a list as a map key"),
        (b"\xd4\x01\x00", "an extension type"),
    ] {
        assert!(msgpack::unpack(&Bytes::from_static(bytes)).is_err(), "{why}");
    }
    let deep = [vec![0x91; msgpack::MAX_DEPTH + 1], vec![0xc0]].concat();
    assert!(msgpack::unpack(&Bytes::from(deep)).is_err(), "nesting past MAX_DEPTH");
}
