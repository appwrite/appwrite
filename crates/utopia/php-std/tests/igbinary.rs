//! `igbinary_unserialize()` against PHP's own decode of the same bytes.
//!
//! Each expectation is `serialize()` of what PHP 8.5 with igbinary 3.2
//! decodes (types, key types, order, and after `$a[] = 'x'` the next free
//! index), so a decoder change that alters any of them fails here.

use bytes::Bytes;
use php_std::json::{self, Flags};
use php_std::{Value, igbinary, serialize};

/// A cache entry as Appwrite writes it, with PHP's view of it: `.ser` is
/// `serialize(igbinary_unserialize(...))`, `.json` its `json_encode()`.
struct Payload {
    name: &'static str,
    igb: &'static [u8],
    json: &'static [u8],
    ser: &'static [u8],
}

macro_rules! payload {
    ($name:literal) => {
        Payload {
            name: $name,
            igb: include_bytes!(concat!("fixtures/igbinary/", $name, ".igb")),
            json: include_bytes!(concat!("fixtures/igbinary/", $name, ".json")),
            ser: include_bytes!(concat!("fixtures/igbinary/", $name, ".ser")),
        }
    };
}

/// A user document, and collection definitions with 20 and 80 attributes
/// (with arrays PHP shares, written as back-references).
const PAYLOADS: [Payload; 3] = [payload!("user"), payload!("definition-20"), payload!("definition-80")];

#[test]
fn cache_payloads_decode_as_in_php() {
    for Payload { name, igb, json: js, ser } in PAYLOADS {
        let decoded = igbinary::unserialize(&Bytes::from_static(igb)).unwrap();
        assert_eq!(String::from_utf8_lossy(&serialize::serialize(&decoded)), String::from_utf8_lossy(ser), "{name}");
        let from_json: Value = json::decode(js, Some(true), 512, Flags::NONE).unwrap();
        assert!(decoded == from_json, "{name}: igbinary and JSON decode differently");
        // Written again and read back: the same value.
        let again = igbinary::unserialize(&Bytes::from(igbinary::serialize(&decoded))).unwrap();
        assert!(again == decoded, "{name}: round trip");
    }
}

/// `$a[] = 'x'` on the decoded array, then `serialize()`.
fn pushed(v: &Value) -> Vec<u8> {
    let Value::Array(a) = v else { panic!("not an array: {v:?}") };
    let mut a = a.clone();
    a.push(Value::from("x")).unwrap();
    serialize::serialize(&Value::Array(a))
}

fn hex(s: &str) -> Bytes {
    Bytes::from((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect::<Vec<_>>())
}

#[test]
fn arrays_decode_as_in_php() {
    // (igbinary_serialize($v), serialize(igbinary_unserialize(...)), the same after `$a[] = 'x'`)
    let cases = [
        // A list, then keys out of order: packed until the gap, as in PHP.
        (
            "0000000214040600110161060111016206051101630602110164",
            r#"a:4:{i:0;s:1:"a";i:1;s:1:"b";i:5;s:1:"c";i:2;s:1:"d";}"#,
            r#"a:5:{i:0;s:1:"a";i:1;s:1:"b";i:5;s:1:"c";i:2;s:1:"d";i:6;s:1:"x";}"#,
        ),
        (
            "00000002140206011101610600110162",
            r#"a:2:{i:1;s:1:"a";i:0;s:1:"b";}"#,
            r#"a:3:{i:1;s:1:"a";i:0;s:1:"b";i:2;s:1:"x";}"#,
        ),
        (
            "000000021402070311016111016b110162",
            r#"a:2:{i:-3;s:1:"a";s:1:"k";s:1:"b";}"#,
            r#"a:3:{i:-3;s:1:"a";s:1:"k";s:1:"b";i:-2;s:1:"x";}"#,
        ),
        // A numeric string key stays a string key (igbinary does not
        // normalise keys), so the next free index is 1.
        (
            "0000000214031101370601060006021101610603",
            r#"a:3:{s:1:"7";i:1;i:0;i:2;s:1:"a";i:3;}"#,
            r#"a:4:{s:1:"7";i:1;i:0;i:2;s:1:"a";i:3;i:1;s:1:"x";}"#,
        ),
        // Shared arrays (`$a = ['ASC']` used three times, and `[]`), written
        // once and back-referenced after.
        (
            "00000002140311016914020600140111016f140106001103415343060114010e010103110165140206001400060101061101610103",
            r#"a:3:{s:1:"i";a:2:{i:0;a:1:{s:1:"o";a:1:{i:0;s:3:"ASC";}}i:1;a:1:{s:1:"o";a:1:{i:0;s:3:"ASC";}}}s:1:"e";a:2:{i:0;a:0:{}i:1;a:0:{}}s:1:"a";a:1:{i:0;s:3:"ASC";}}"#,
            r#"a:4:{s:1:"i";a:2:{i:0;a:1:{s:1:"o";a:1:{i:0;s:3:"ASC";}}i:1;a:1:{s:1:"o";a:1:{i:0;s:3:"ASC";}}}s:1:"e";a:2:{i:0;a:0:{}i:1;a:0:{}}s:1:"a";a:1:{i:0;s:3:"ASC";}i:0;s:1:"x";}"#,
        ),
        // A PHP reference (`[&$x, &$x]`) and scalars of every type; the
        // reference reads as a copy (PHP: `i:1;R:2;`).
        (
            "0000000214080600250c3ff8000000000000060125010111016e00110174051101660411036269672180000000000000001101750a0001117011017311306c6f6e6720737472696e67206c6f6e6720737472696e67206c6f6e6720737472696e67206c6f6e6720737472696e6720",
            r#"a:8:{i:0;d:1.5;i:1;d:1.5;s:1:"n";N;s:1:"t";b:1;s:1:"f";b:0;s:3:"big";i:-9223372036854775808;s:1:"u";i:70000;s:1:"s";s:48:"long string long string long string long string ";}"#,
            r#"a:9:{i:0;d:1.5;i:1;d:1.5;s:1:"n";N;s:1:"t";b:1;s:1:"f";b:0;s:3:"big";i:-9223372036854775808;s:1:"u";i:70000;s:1:"s";s:48:"long string long string long string long string ";i:2;s:1:"x";}"#,
        ),
    ];
    for (igb, decoded, after_push) in cases {
        let v = igbinary::unserialize(&hex(igb)).unwrap();
        assert_eq!(String::from_utf8_lossy(&serialize::serialize(&v)), decoded, "{igb}");
        assert_eq!(String::from_utf8_lossy(&pushed(&v)), after_push, "{igb}");
    }
}

/// A small deterministic generator (xorshift64*), so failures reproduce.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A value of the shapes cache entries hold: strings drawn from a small
/// pool (so the string table is used), empty arrays (written as
/// back-references), lists, maps, `stdClass` objects and every scalar type.
fn arbitrary(rng: &mut Rng, depth: u32) -> Value {
    use php_std::types::{Array, ArrayKey};
    const POOL: [&str; 6] =
        ["", "$id", "attributes", "read(\"any\")", "a fairly long string, long enough to share", "7"];
    let container = depth < 6 && rng.below(3) == 0;
    if !container {
        return match rng.below(9) {
            0 => Value::Null,
            1 => Value::Bool(rng.below(2) == 0),
            2 => Value::Int(rng.next() as i64 >> rng.below(64)),
            3 => Value::Float(f64::from_bits(rng.next() & !(0x7ff << 52)) * if rng.below(2) == 0 { 1.0 } else { -1.0 }),
            4 => Value::Int(rng.below(300) as i64 - 150),
            _ => Value::from(POOL[rng.below(POOL.len() as u64) as usize]),
        };
    }
    let n = rng.below(8);
    let mut a = Array::new();
    let object = rng.below(5) == 0;
    for i in 0..n {
        // Property names stay strings ("70" too, which an array key would
        // turn into an integer), so they draw from names that are not numeric.
        let key = if object {
            ArrayKey::from(format!("p{}{}", POOL[rng.below(POOL.len() as u64) as usize], rng.below(3)).as_str())
        } else if rng.below(2) == 0 {
            ArrayKey::from(format!("{}{}", POOL[rng.below(POOL.len() as u64) as usize], rng.below(3)).as_str())
        } else if rng.below(4) == 0 {
            ArrayKey::Int(rng.next() as i64 >> rng.below(64))
        } else {
            ArrayKey::Int(i as i64)
        };
        a.set(key, arbitrary(rng, depth + 1));
    }
    if object { Value::Object(a) } else { Value::Array(a) }
}

/// Values written as PHP writes them read back to the same value, and are
/// written again byte for byte.
#[test]
fn arbitrary_values_round_trip_byte_for_byte() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for i in 0..20_000 {
        let value = arbitrary(&mut rng, 0);
        let written = Bytes::from(igbinary::serialize(&value));
        let read = igbinary::unserialize(&written).unwrap_or_else(|e| panic!("{i}: {e}"));
        assert!(read == value, "{i}: read back differently: {value:?} vs {read:?}");
        assert_eq!(igbinary::serialize(&read), written.as_ref(), "{i}");
    }
}

/// Damaged cache entries (bytes flipped, cut short, or spliced) read as a
/// value or an error, never a panic, and within the limits.
#[test]
fn damaged_payloads_never_panic() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for Payload { name, igb, .. } in PAYLOADS {
        for _ in 0..3_000 {
            let mut b = igb.to_vec();
            match rng.below(3) {
                0 => {
                    for _ in 0..1 + rng.below(4) {
                        let at = 4 + rng.below(b.len() as u64 - 4) as usize;
                        b[at] = rng.next() as u8;
                    }
                }
                1 => b.truncate(4 + rng.below(b.len() as u64 - 4) as usize),
                _ => {
                    let (from, at) = (rng.below(b.len() as u64) as usize, 4 + rng.below(b.len() as u64 - 4) as usize);
                    let piece = b[from..].to_vec();
                    b.splice(at..at, piece.into_iter().take(64));
                }
            }
            if let Ok(v) = igbinary::unserialize(&Bytes::from(b)) {
                // What reads must also write.
                let _ = igbinary::serialize(&v);
            }
        }
        let _ = name;
    }
}
