//! CBOR (RFC 8949) for PHP values: the same layout as [`crate::msgpack`]
//! (list → array, other arrays → map, `stdClass` → a map whose first key is
//! null, mapped to the class name, floats as float 64), strings as text when
//! they are UTF-8 and as byte strings otherwise.

use bytes::Bytes;
use php_std::types::{Array, ArrayKey, KeyRef, Str, Value};

const MAX_DEPTH: usize = php_std::igbinary::MAX_DEPTH;

pub fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    write(&mut out, value);
    out
}

fn head(out: &mut Vec<u8>, major: u8, n: u64) {
    let m = major << 5;
    match n {
        0..=23 => out.push(m | n as u8),
        24..=0xff => out.extend_from_slice(&[m | 24, n as u8]),
        0x100..=0xffff => {
            out.push(m | 25);
            out.extend_from_slice(&(n as u16).to_be_bytes())
        }
        0x1_0000..=0xffff_ffff => {
            out.push(m | 26);
            out.extend_from_slice(&(n as u32).to_be_bytes())
        }
        _ => {
            out.push(m | 27);
            out.extend_from_slice(&n.to_be_bytes())
        }
    }
}

fn int(out: &mut Vec<u8>, i: i64) {
    if i >= 0 { head(out, 0, i as u64) } else { head(out, 1, !(i as u64)) }
}

fn string(out: &mut Vec<u8>, s: &[u8]) {
    head(out, if std::str::from_utf8(s).is_ok() { 3 } else { 2 }, s.len() as u64);
    out.extend_from_slice(s);
}

fn write(out: &mut Vec<u8>, value: &Value) {
    match value {
        Value::Null => out.push(0xf6),
        Value::Bool(b) => out.push(if *b { 0xf5 } else { 0xf4 }),
        Value::Int(i) => int(out, *i),
        Value::Float(f) => {
            out.push(0xfb);
            out.extend_from_slice(&f.to_be_bytes())
        }
        Value::Str(s) => string(out, s.as_bytes()),
        Value::Array(items) if items.is_list() => {
            head(out, 4, items.len() as u64);
            for item in items.values() {
                write(out, item)
            }
        }
        Value::Object(items) => {
            head(out, 5, items.len() as u64 + 1);
            out.push(0xf6);
            string(out, b"stdClass");
            for (key, item) in items.iter() {
                match key {
                    KeyRef::Int(i) => int(out, i),
                    KeyRef::Str(s) => string(out, s),
                }
                write(out, item);
            }
        }
        Value::Array(items) => {
            head(out, 5, items.len() as u64);
            for (key, item) in items.iter() {
                match key {
                    KeyRef::Int(i) => int(out, i),
                    KeyRef::Str(s) => string(out, s),
                }
                write(out, item);
            }
        }
        Value::Ext(_) => unreachable!(),
    }
}

#[derive(Debug)]
pub struct Invalid(#[allow(dead_code)] pub &'static str);

pub fn decode(bytes: &Bytes) -> Result<Value, Invalid> {
    let mut r = Reader { bytes, at: 0 };
    let v = r.value(0)?;
    if r.at != bytes.len() {
        return Err(Invalid("trailing bytes"));
    }
    Ok(v)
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
    fn arg(&mut self, info: u8) -> Result<u64, Invalid> {
        Ok(match info {
            0..=23 => info as u64,
            24 => self.take(1)?[0] as u64,
            25 => u16::from_be_bytes(self.take(2)?.try_into().unwrap()) as u64,
            26 => u32::from_be_bytes(self.take(4)?.try_into().unwrap()) as u64,
            27 => u64::from_be_bytes(self.take(8)?.try_into().unwrap()),
            _ => return Err(Invalid("indefinite lengths are not written")),
        })
    }
    fn count(&self, n: u64) -> Result<usize, Invalid> {
        if n > (self.bytes.len() - self.at) as u64 { Err(Invalid("length past the end")) } else { Ok(n as usize) }
    }
    fn value(&mut self, depth: usize) -> Result<Value, Invalid> {
        let b = self.take(1)?[0];
        let (major, info) = (b >> 5, b & 0x1f);
        Ok(match major {
            0 => {
                let n = self.arg(info)?;
                i64::try_from(n).map_or(Value::Float(n as f64), Value::Int)
            }
            1 => {
                let n = self.arg(info)?;
                i64::try_from(n).map_or(Value::Float(-1.0 - n as f64), |n| Value::Int(-1 - n))
            }
            2 | 3 => {
                let n = self.arg(info)?;
                let n = self.count(n)?;
                let start = self.at;
                self.take(n)?;
                Value::Str(Str::share(self.bytes, start..start + n))
            }
            4 | 5 => {
                if depth >= MAX_DEPTH {
                    return Err(Invalid("too deep"));
                }
                let n = self.arg(info)?;
                let n = self.count(n)?;
                if major == 4 {
                    let mut items = Vec::with_capacity(n);
                    for _ in 0..n {
                        items.push(self.value(depth + 1)?)
                    }
                    Value::Array(Array::from_list(items))
                } else {
                    // `{null: "stdClass", ...}`: an object.
                    let object = n > 0 && self.bytes.get(self.at) == Some(&0xf6);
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
                            Value::Str(s) if object => ArrayKey::Str(s),
                            Value::Str(s) => ArrayKey::normalize(s),
                            _ => return Err(Invalid("map key")),
                        };
                        let v = self.value(depth + 1)?;
                        items.set(key, v);
                    }
                    if object { Value::Object(items) } else { Value::Array(items) }
                }
            }
            7 => match info {
                20 => Value::Bool(false),
                21 => Value::Bool(true),
                22 => Value::Null,
                27 => Value::Float(f64::from_be_bytes(self.take(8)?.try_into().unwrap())),
                _ => return Err(Invalid("simple value")),
            },
            _ => return Err(Invalid("tags are not written")),
        })
    }
}
