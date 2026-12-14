//! MessagePack for PHP values, as the PECL msgpack extension (3.0, default
//! `msgpack.php_only=1`) lays them out: a list (keys 0..n-1, the empty array
//! included) is an array, any other array a map with integer or string keys;
//! a `stdClass` is a map whose first key is nil, mapped to the class name;
//! strings are `str` whatever their bytes; floats are always float 64 so `1.0`
//! stays a float.

use bytes::Bytes;
use php_std::types::{Array, ArrayKey, KeyRef, Str, Value};

/// Deepest nesting a payload may have; igbinary's limit.
const MAX_DEPTH: usize = php_std::igbinary::MAX_DEPTH;

pub fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    write(&mut out, value);
    out
}

fn write(out: &mut Vec<u8>, value: &Value) {
    match value {
        Value::Null => rmp::encode::write_nil(out).unwrap(),
        Value::Bool(b) => rmp::encode::write_bool(out, *b).unwrap(),
        Value::Int(i) => {
            rmp::encode::write_sint(out, *i).unwrap();
        }
        Value::Float(f) => rmp::encode::write_f64(out, *f).unwrap(),
        Value::Str(s) => write_str(out, s.as_bytes()),
        Value::Array(items) => write_array(out, items),
        // stdClass: `{nil: "stdClass", ...properties}`, as the extension writes it.
        Value::Object(props) => {
            rmp::encode::write_map_len(out, props.len() as u32 + 1).unwrap();
            rmp::encode::write_nil(out).unwrap();
            write_str(out, b"stdClass");
            write_entries(out, props);
        }
        Value::Ext(_) => unreachable!("cache values hold no other objects"),
    }
}

fn write_str(out: &mut Vec<u8>, s: &[u8]) {
    rmp::encode::write_str_len(out, s.len() as u32).unwrap();
    out.extend_from_slice(s);
}

fn write_array(out: &mut Vec<u8>, items: &Array) {
    if items.is_list() {
        rmp::encode::write_array_len(out, items.len() as u32).unwrap();
        for item in items.values() {
            write(out, item);
        }
    } else {
        write_map(out, items);
    }
}

fn write_map(out: &mut Vec<u8>, items: &Array) {
    rmp::encode::write_map_len(out, items.len() as u32).unwrap();
    write_entries(out, items);
}

fn write_entries(out: &mut Vec<u8>, items: &Array) {
    for (key, item) in items.iter() {
        match key {
            KeyRef::Int(i) => {
                rmp::encode::write_sint(out, i).unwrap();
            }
            KeyRef::Str(s) => write_str(out, s),
        }
        write(out, item);
    }
}

#[derive(Debug)]
pub struct Invalid(#[allow(dead_code)] pub &'static str);

pub fn decode(bytes: &Bytes) -> Result<Value, Invalid> {
    let mut reader = Reader { bytes, at: 0 };
    let value = reader.value(0)?;
    if reader.at != bytes.len() {
        return Err(Invalid("trailing bytes"));
    }
    Ok(value)
}

struct Reader<'a> {
    bytes: &'a Bytes,
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], Invalid> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len()).ok_or(Invalid("truncated"))?;
        let s = &self.bytes[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, Invalid> {
        Ok(self.take(1)?[0])
    }
    fn be<const N: usize>(&mut self) -> Result<[u8; N], Invalid> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn len(&mut self, size: u8) -> Result<usize, Invalid> {
        Ok(match size {
            1 => self.u8()? as usize,
            2 => u16::from_be_bytes(self.be()?) as usize,
            _ => u32::from_be_bytes(self.be()?) as usize,
        })
    }
    fn string(&mut self, n: usize) -> Result<Str, Invalid> {
        let start = self.at;
        self.take(n)?;
        Ok(Str::share(self.bytes, start..start + n))
    }
    /// A container's length, refused when the rest of the payload cannot hold
    /// that many elements (one byte each at least): no allocation bombs.
    fn count(&self, n: usize) -> Result<usize, Invalid> {
        if n > self.bytes.len() - self.at { Err(Invalid("length past the end")) } else { Ok(n) }
    }
    fn value(&mut self, depth: usize) -> Result<Value, Invalid> {
        let marker = self.u8()?;
        Ok(match marker {
            0x00..=0x7f => Value::Int(marker as i64),
            0xe0..=0xff => Value::Int(marker as i8 as i64),
            0xc0 => Value::Null,
            0xc2 => Value::Bool(false),
            0xc3 => Value::Bool(true),
            0xcc => Value::Int(self.u8()? as i64),
            0xcd => Value::Int(u16::from_be_bytes(self.be()?) as i64),
            0xce => Value::Int(u32::from_be_bytes(self.be()?) as i64),
            0xcf => {
                let u = u64::from_be_bytes(self.be()?);
                // Past i64: PHP's extension gives a float.
                i64::try_from(u).map_or(Value::Float(u as f64), Value::Int)
            }
            0xd0 => Value::Int(self.u8()? as i8 as i64),
            0xd1 => Value::Int(i16::from_be_bytes(self.be()?) as i64),
            0xd2 => Value::Int(i32::from_be_bytes(self.be()?) as i64),
            0xd3 => Value::Int(i64::from_be_bytes(self.be()?)),
            0xca => Value::Float(f32::from_be_bytes(self.be()?) as f64),
            0xcb => Value::Float(f64::from_be_bytes(self.be()?)),
            0xa0..=0xbf => Value::Str(self.string((marker & 0x1f) as usize)?),
            0xd9 | 0xc4 => {
                let n = self.len(1)?;
                Value::Str(self.string(n)?)
            }
            0xda | 0xc5 => {
                let n = self.len(2)?;
                Value::Str(self.string(n)?)
            }
            0xdb | 0xc6 => {
                let n = self.len(4)?;
                Value::Str(self.string(n)?)
            }
            0x90..=0x9f => self.list((marker & 0x0f) as usize, depth)?,
            0xdc => {
                let n = self.len(2)?;
                self.list(n, depth)?
            }
            0xdd => {
                let n = self.len(4)?;
                self.list(n, depth)?
            }
            0x80..=0x8f => self.map((marker & 0x0f) as usize, depth)?,
            0xde => {
                let n = self.len(2)?;
                self.map(n, depth)?
            }
            0xdf => {
                let n = self.len(4)?;
                self.map(n, depth)?
            }
            _ => return Err(Invalid("unsupported marker")),
        })
    }
    fn list(&mut self, n: usize, depth: usize) -> Result<Value, Invalid> {
        if depth >= MAX_DEPTH {
            return Err(Invalid("too deep"));
        }
        let n = self.count(n)?;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            items.push(self.value(depth + 1)?);
        }
        Ok(Value::Array(Array::from_list(items)))
    }
    fn map(&mut self, n: usize, depth: usize) -> Result<Value, Invalid> {
        if depth >= MAX_DEPTH {
            return Err(Invalid("too deep"));
        }
        let n = self.count(n)?;
        // `{nil: <class>, ...}`: an object. Only `stdClass` is ever cached.
        let object = n > 0 && self.bytes.get(self.at) == Some(&0xc0);
        let mut n = n;
        if object {
            self.at += 1;
            match self.value(depth + 1)? {
                Value::Str(class) if class.as_bytes() == b"stdClass" => {}
                _ => return Err(Invalid("an object of another class")),
            }
            n -= 1;
        }
        let mut items = Array::with_capacity(n);
        for _ in 0..n {
            let key = match self.value(depth + 1)? {
                Value::Int(i) => ArrayKey::Int(i),
                // PHP turns "7" into the integer key 7, as decoding into an array does.
                Value::Str(s) if object => ArrayKey::Str(s),
                Value::Str(s) => ArrayKey::normalize(s),
                _ => return Err(Invalid("map key is not an int or a string")),
            };
            let value = self.value(depth + 1)?;
            items.set(key, value);
        }
        Ok(if object { Value::Object(items) } else { Value::Array(items) })
    }
}
