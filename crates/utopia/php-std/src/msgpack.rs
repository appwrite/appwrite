//! `msgpack_pack` and `msgpack_unpack`, byte-identical to the PECL msgpack
//! extension (3.0, default ini: `msgpack.php_only=1`,
//! `msgpack.use_str8_serialization=1`, `msgpack.force_f32=0`).
//!
//! | PHP | Rust |
//! |---|---|
//! | `msgpack_pack($v)` | [`pack`] |
//! | `msgpack_unpack($s)` | [`unpack`] (strings share the input buffer) |
//!
//! The data is standard [MessagePack](https://msgpack.org/): any MessagePack
//! reader reads it. PHP values map onto it as the extension maps them:
//!
//! - `null`, booleans: nil, false, true.
//! - Integers: the smallest positive fixint, `uint 8/16/32/64`, negative
//!   fixint or `int 8/16/32/64` that holds them.
//! - Floats: always `float 64`, so `1.0` stays a float.
//! - Strings: `str` (fixstr, `str 8/16/32`) whatever their bytes; PHP strings
//!   need not be UTF-8, and `bin` reads back as a string too.
//! - Arrays: a list (keys `0..n-1` in order, `[]` included) is an array; any
//!   other array is a map with integer and string keys. Reading a map, a
//!   canonical decimal string key becomes an integer key, as in PHP.
//! - `stdClass`: a map whose first key is nil, mapped to the class name, then
//!   the properties, whose names stay strings. This is the extension's
//!   `php_only` convention; it is what keeps `{}` (a user's empty `prefs`)
//!   from coming back as `[]`.
//!
//! Objects of other classes, PHP references and the extension's other
//! `php_only` markers are [`Error::Unsupported`]: cached values hold none.
//!
//! Limits: reading is bounded by its input whatever the bytes. Nesting stays
//! within [`MAX_DEPTH`], and a container's length is refused when the rest of
//! the input cannot hold that many elements, so no length reserves more than
//! the input's size. Writing refuses nesting deeper than [`MAX_DEPTH`].

use bytes::Bytes;

use crate::types::{Array, ArrayKey, Extension, KeyRef, Str, Value};

/// Deepest nesting [`pack`] writes and [`unpack`] reads. Reading recurses,
/// so this stays far below what a thread's stack holds, even unoptimised;
/// cached values nest a dozen levels or so. (rybakit/msgpack.php's default
/// is the same; PECL msgpack reads deeper.)
pub const MAX_DEPTH: usize = 128;

/// The class name an object map carries: the only class cached values hold.
const STD_CLASS: &[u8] = b"stdClass";

/// Why a value cannot be packed or bytes cannot be unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Bytes that are not one MessagePack value: truncated, trailing bytes,
    /// a marker MessagePack does not define, a map key that is not an integer
    /// or a string.
    Invalid(&'static str),
    /// Data a [`Value`] cannot hold or this format does not carry: objects of
    /// other classes, extension types, PHP references, nesting deeper than
    /// [`MAX_DEPTH`].
    Unsupported(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Invalid(why) | Error::Unsupported(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Error {}

/// `msgpack_pack($value)`.
///
/// ```
/// use php_std::msgpack;
/// use php_std::types::{Array, Value};
///
/// let list: Value = Value::Array(Array::from_list(vec![Value::Int(1), Value::Float(1.0)]));
/// assert_eq!(msgpack::pack(&list)?, b"\x92\x01\xcb\x3f\xf0\0\0\0\0\0\0");
/// let empty: Value = Value::Object(Array::new());
/// assert_eq!(msgpack::pack(&empty)?, b"\x81\xc0\xa8stdClass");
/// # Ok::<(), msgpack::Error>(())
/// ```
pub fn pack<X: Extension>(value: &Value<X>) -> Result<Vec<u8>, Error> {
    let mut out = Vec::with_capacity(256);
    write(&mut out, value, 0)?;
    Ok(out)
}

fn write<X: Extension>(out: &mut Vec<u8>, value: &Value<X>, depth: usize) -> Result<(), Error> {
    match value {
        Value::Null => out.push(0xc0),
        Value::Bool(b) => out.push(if *b { 0xc3 } else { 0xc2 }),
        Value::Int(i) => write_int(out, *i),
        Value::Float(f) => {
            out.push(0xcb);
            out.extend_from_slice(&f.to_bits().to_be_bytes());
        }
        Value::Str(s) => write_str(out, s.as_bytes()),
        Value::Array(items) => {
            if depth >= MAX_DEPTH {
                return Err(Error::Unsupported("nesting deeper than msgpack::MAX_DEPTH"));
            }
            if items.is_list() {
                write_len(out, items.len(), 0x90, 0xdc);
                for item in items.values() {
                    write(out, item, depth + 1)?;
                }
            } else {
                write_len(out, items.len(), 0x80, 0xde);
                write_entries(out, items, depth)?;
            }
        }
        Value::Object(properties) => {
            if depth >= MAX_DEPTH {
                return Err(Error::Unsupported("nesting deeper than msgpack::MAX_DEPTH"));
            }
            write_len(out, properties.len() + 1, 0x80, 0xde);
            out.push(0xc0);
            write_str(out, STD_CLASS);
            write_entries(out, properties, depth)?;
        }
        Value::Ext(_) => return Err(Error::Unsupported("an object of a class other than stdClass")),
    }
    Ok(())
}

fn write_entries<X: Extension>(out: &mut Vec<u8>, items: &Array<X>, depth: usize) -> Result<(), Error> {
    for (key, item) in items.iter() {
        match key {
            KeyRef::Int(i) => write_int(out, i),
            KeyRef::Str(s) => write_str(out, s),
        }
        write(out, item, depth + 1)?;
    }
    Ok(())
}

fn write_int(out: &mut Vec<u8>, i: i64) {
    match i {
        0..=0x7f => out.push(i as u8),
        0x80..=0xff => out.extend_from_slice(&[0xcc, i as u8]),
        0x100..=0xffff => {
            out.push(0xcd);
            out.extend_from_slice(&(i as u16).to_be_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(0xce);
            out.extend_from_slice(&(i as u32).to_be_bytes());
        }
        0x1_0000_0000.. => {
            out.push(0xcf);
            out.extend_from_slice(&(i as u64).to_be_bytes());
        }
        -32..=-1 => out.push(i as i8 as u8),
        -0x80..=-33 => out.extend_from_slice(&[0xd0, i as i8 as u8]),
        -0x8000..=-0x81 => {
            out.push(0xd1);
            out.extend_from_slice(&(i as i16).to_be_bytes());
        }
        -0x8000_0000..=-0x8001 => {
            out.push(0xd2);
            out.extend_from_slice(&(i as i32).to_be_bytes());
        }
        _ => {
            out.push(0xd3);
            out.extend_from_slice(&i.to_be_bytes());
        }
    }
}

fn write_str(out: &mut Vec<u8>, s: &[u8]) {
    match s.len() {
        n @ 0..=31 => out.push(0xa0 | n as u8),
        n @ 32..=0xff => out.extend_from_slice(&[0xd9, n as u8]),
        n @ 0x100..=0xffff => {
            out.push(0xda);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            out.push(0xdb);
            out.extend_from_slice(&(n as u32).to_be_bytes());
        }
    }
    out.extend_from_slice(s);
}

/// An array's or map's length: the fix form up to 15, then 16 or 32 bits.
fn write_len(out: &mut Vec<u8>, n: usize, fix: u8, marker16: u8) {
    match n {
        0..=15 => out.push(fix | n as u8),
        0x10..=0xffff => {
            out.push(marker16);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        _ => {
            out.push(marker16 + 1);
            out.extend_from_slice(&(n as u32).to_be_bytes());
        }
    }
}

/// `msgpack_unpack($data)`: the one value `input` holds.
///
/// ```
/// use bytes::Bytes;
/// use php_std::msgpack;
/// use php_std::types::{Array, ArrayKey, Value};
///
/// // A map with the key "7" reads as PHP reads it: the integer key 7.
/// let value = msgpack::unpack(&Bytes::from_static(b"\x81\xa17\xa1x"))?;
/// assert_eq!(value, Value::Array(Array::from_entries([(ArrayKey::Int(7), Value::from("x"))], None)));
/// assert!(msgpack::unpack(&Bytes::from_static(b"\x92\x01")).is_err(), "truncated");
/// # Ok::<(), msgpack::Error>(())
/// ```
pub fn unpack(input: &Bytes) -> Result<Value, Error> {
    let mut reader = Reader { input, at: 0 };
    let value = reader.value(0)?;
    if reader.at != input.len() {
        return Err(Error::Invalid("bytes after the value"));
    }
    Ok(value)
}

struct Reader<'a> {
    input: &'a Bytes,
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], Error> {
        let end = self.at.checked_add(n).filter(|&end| end <= self.input.len()).ok_or(Error::Invalid("truncated"))?;
        let bytes = &self.input[self.at..end];
        self.at = end;
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().expect("took N bytes"))
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<usize, Error> {
        Ok(u16::from_be_bytes(self.array()?) as usize)
    }

    fn u32(&mut self) -> Result<usize, Error> {
        Ok(u32::from_be_bytes(self.array()?) as usize)
    }

    fn string(&mut self, n: usize) -> Result<Str, Error> {
        let start = self.at;
        self.take(n)?;
        Ok(Str::share(self.input, start..start + n))
    }

    /// A container's length, refused when the rest of the input cannot hold
    /// that many elements (each takes a byte at least).
    fn count(&self, n: usize) -> Result<usize, Error> {
        if n > self.input.len() - self.at { Err(Error::Invalid("a length past the end of the input")) } else { Ok(n) }
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        let marker = self.u8()?;
        Ok(match marker {
            0x00..=0x7f => Value::Int(i64::from(marker)),
            0xe0..=0xff => Value::Int(i64::from(marker as i8)),
            0xc0 => Value::Null,
            0xc2 => Value::Bool(false),
            0xc3 => Value::Bool(true),
            0xcc => Value::Int(i64::from(self.u8()?)),
            0xcd => Value::Int(self.u16()? as i64),
            0xce => Value::Int(self.u32()? as i64),
            0xcf => {
                let u = u64::from_be_bytes(self.array()?);
                // Past PHP_INT_MAX the extension gives a float.
                i64::try_from(u).map_or(Value::Float(u as f64), Value::Int)
            }
            0xd0 => Value::Int(i64::from(self.u8()? as i8)),
            0xd1 => Value::Int(i64::from(i16::from_be_bytes(self.array()?))),
            0xd2 => Value::Int(i64::from(i32::from_be_bytes(self.array()?))),
            0xd3 => Value::Int(i64::from_be_bytes(self.array()?)),
            0xca => Value::Float(f64::from(f32::from_be_bytes(self.array()?))),
            0xcb => Value::Float(f64::from_be_bytes(self.array()?)),
            0xa0..=0xbf => Value::Str(self.string(usize::from(marker & 0x1f))?),
            0xd9 | 0xc4 => {
                let n = usize::from(self.u8()?);
                Value::Str(self.string(n)?)
            }
            0xda | 0xc5 => {
                let n = self.u16()?;
                Value::Str(self.string(n)?)
            }
            0xdb | 0xc6 => {
                let n = self.u32()?;
                Value::Str(self.string(n)?)
            }
            0x90..=0x9f => self.list(usize::from(marker & 0x0f), depth)?,
            0xdc => {
                let n = self.u16()?;
                self.list(n, depth)?
            }
            0xdd => {
                let n = self.u32()?;
                self.list(n, depth)?
            }
            0x80..=0x8f => self.map(usize::from(marker & 0x0f), depth)?,
            0xde => {
                let n = self.u16()?;
                self.map(n, depth)?
            }
            0xdf => {
                let n = self.u32()?;
                self.map(n, depth)?
            }
            0xc7..=0xc9 | 0xd4..=0xd8 => return Err(Error::Unsupported("an extension type")),
            0xc1 => return Err(Error::Invalid("the never-used marker 0xc1")),
        })
    }

    fn list(&mut self, n: usize, depth: usize) -> Result<Value, Error> {
        if depth >= MAX_DEPTH {
            return Err(Error::Unsupported("nesting deeper than msgpack::MAX_DEPTH"));
        }
        let n = self.count(n)?;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            items.push(self.value(depth + 1)?);
        }
        Ok(Value::Array(Array::from_list(items)))
    }

    fn map(&mut self, n: usize, depth: usize) -> Result<Value, Error> {
        if depth >= MAX_DEPTH {
            return Err(Error::Unsupported("nesting deeper than msgpack::MAX_DEPTH"));
        }
        let mut n = self.count(n)?;
        // `{nil: <class>, ...}`: an object (`php_only`).
        let object = n > 0 && self.input.get(self.at) == Some(&0xc0);
        if object {
            self.at += 1;
            match self.value(depth + 1)? {
                Value::Str(class) if class.as_bytes() == STD_CLASS => {}
                _ => return Err(Error::Unsupported("an object of a class other than stdClass")),
            }
            n -= 1;
        }
        let mut items = Array::with_capacity(n);
        for _ in 0..n {
            let key = match self.value(depth + 1)? {
                Value::Int(i) => ArrayKey::Int(i),
                // Property names stay as written; array keys are normalised.
                Value::Str(s) if object => ArrayKey::Str(s),
                Value::Str(s) => ArrayKey::normalize(s),
                _ => return Err(Error::Invalid("a map key that is not an integer or a string")),
            };
            let value = self.value(depth + 1)?;
            items.set(key, value);
        }
        Ok(if object { Value::Object(items) } else { Value::Array(items) })
    }
}
