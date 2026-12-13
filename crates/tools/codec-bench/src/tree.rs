//! A PHP value as a plain serde enum, for the formats that are not
//! self-describing (postcard, bitcode): what a Rust-only cache of dynamic
//! documents would store.

use php_std::types::{Array, ArrayKey, KeyRef, Str, Value};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Key {
    Int(i64),
    Str(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Tree {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    // Byte strings: PHP strings need not be UTF-8.
    Str(#[serde(with = "serde_bytes_compat")] Vec<u8>),
    List(Vec<Tree>),
    Map(Vec<(Key, Tree)>),
    Object(Vec<(Key, Tree)>),
}

mod serde_bytes_compat {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(v)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        // postcard and bitcode both hand back owned bytes through a byte buf.
        let v: serde_bytes_like::ByteBuf = Deserialize::deserialize(d)?;
        Ok(v.0)
    }
    pub mod serde_bytes_like {
        use serde::de::{Deserialize, Deserializer, Error, SeqAccess, Visitor};
        pub struct ByteBuf(pub Vec<u8>);
        impl<'de> Deserialize<'de> for ByteBuf {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct V;
                impl<'de> Visitor<'de> for V {
                    type Value = ByteBuf;
                    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                        f.write_str("bytes")
                    }
                    fn visit_bytes<E: Error>(self, v: &[u8]) -> Result<ByteBuf, E> {
                        Ok(ByteBuf(v.to_vec()))
                    }
                    fn visit_byte_buf<E: Error>(self, v: Vec<u8>) -> Result<ByteBuf, E> {
                        Ok(ByteBuf(v))
                    }
                    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<ByteBuf, A::Error> {
                        let mut v = Vec::new();
                        while let Some(b) = a.next_element()? {
                            v.push(b)
                        }
                        Ok(ByteBuf(v))
                    }
                }
                d.deserialize_byte_buf(V)
            }
        }
    }
}

fn key(k: KeyRef) -> Key {
    match k {
        KeyRef::Int(i) => Key::Int(i),
        KeyRef::Str(s) => Key::Str(String::from_utf8_lossy(s).into_owned()),
    }
}

impl From<&Value> for Tree {
    fn from(v: &Value) -> Self {
        match v {
            Value::Null => Tree::Null,
            Value::Bool(b) => Tree::Bool(*b),
            Value::Int(i) => Tree::Int(*i),
            Value::Float(f) => Tree::Float(*f),
            Value::Str(s) => Tree::Str(s.as_bytes().to_vec()),
            Value::Array(a) if a.is_list() => Tree::List(a.values().map(Tree::from).collect()),
            Value::Array(a) => Tree::Map(a.iter().map(|(k, v)| (key(k), Tree::from(v))).collect()),
            Value::Object(a) => Tree::Object(a.iter().map(|(k, v)| (key(k), Tree::from(v))).collect()),
            Value::Ext(_) => unreachable!(),
        }
    }
}

fn array_key(k: Key) -> ArrayKey {
    match k {
        Key::Int(i) => ArrayKey::Int(i),
        Key::Str(s) => ArrayKey::Str(Str::from(s)),
    }
}

impl From<Tree> for Value {
    fn from(t: Tree) -> Self {
        match t {
            Tree::Null => Value::Null,
            Tree::Bool(b) => Value::Bool(b),
            Tree::Int(i) => Value::Int(i),
            Tree::Float(f) => Value::Float(f),
            Tree::Str(s) => Value::Str(Str::from(s)),
            Tree::List(l) => Value::Array(Array::from_list(l.into_iter().map(Value::from).collect())),
            Tree::Map(m) => {
                Value::Array(Array::from_entries(m.into_iter().map(|(k, v)| (array_key(k), Value::from(v))), None))
            }
            Tree::Object(m) => {
                Value::Object(Array::from_entries(m.into_iter().map(|(k, v)| (array_key(k), Value::from(v))), None))
            }
        }
    }
}
