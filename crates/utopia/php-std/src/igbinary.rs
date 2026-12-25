//! `igbinary_serialize` and `igbinary_unserialize`, byte-identical to the
//! igbinary extension (3.2, format version 2, `igbinary.compact_strings=On`)
//! of the PHP image. Appwrite's cache and queue payloads use it.
//!
//! | PHP | Rust |
//! |---|---|
//! | `igbinary_serialize($v)` | [`serialize`] |
//! | `igbinary_unserialize($s)` | [`unserialize`] (strings share the input buffer) |
//! | its warnings (`igbinary_unserialize_*: ...`) | [`Error::Invalid`] |
//!
//! The format: a 4-byte version header (`00 00 00 02`), then one value.
//! Integers take the smallest of 1, 2, 4 or 8 bytes with the sign in the
//! type; floats are IEEE 754 big-endian; every non-empty string (values,
//! keys, class names) is written once and referenced by its index after
//! that; arrays and objects are a count and key/value pairs; containers
//! get a reference id in pre-order for back-references.
//!
//! Identity: PHP writes a back-reference when the same array or object
//! instance appears twice, which a [`Value`] (no identity) cannot know. The
//! engine shares one immutable empty array (`[]` literals, `json_decode`,
//! `unserialize`, `igbinary_unserialize`), so [`serialize`] writes every
//! empty array after the first as a back-reference to it, as PHP does for
//! such data. Back-references PHP wrote for other shared instances or PHP
//! references read as copies, and are written in full again.
//! Objects of other classes (`__PHP_Incomplete_Class` in PHP), recursive
//! structures and nesting deeper than [`MAX_DEPTH`] are [`Error::Unsupported`].
//!
//! Limits: reading is bounded by its input, whatever the bytes. Nesting,
//! counting what back-references copy in, stays within [`MAX_DEPTH`]; chains
//! of `REF` markers are read in a loop; the value read, with every
//! back-reference and repeated string counted in full, stays within
//! [`expansion_budget`]; and room reserved ahead for array entries never
//! exceeds the input's length. Data PHP writes stays far within them.

use std::collections::HashMap;
use std::fmt;

use bytes::Bytes;

use crate::types::{Array, ArrayKey, Extension, KeyRef, Str, Value};

const NULL: u8 = 0x00;
const REF8: u8 = 0x01;
const REF16: u8 = 0x02;
const REF32: u8 = 0x03;
const FALSE: u8 = 0x04;
const TRUE: u8 = 0x05;
const LONG8P: u8 = 0x06;
const LONG8N: u8 = 0x07;
const LONG16P: u8 = 0x08;
const LONG16N: u8 = 0x09;
const LONG32P: u8 = 0x0a;
const LONG32N: u8 = 0x0b;
const DOUBLE: u8 = 0x0c;
const STRING_EMPTY: u8 = 0x0d;
const STRING_ID8: u8 = 0x0e;
const STRING_ID16: u8 = 0x0f;
const STRING_ID32: u8 = 0x10;
const STRING8: u8 = 0x11;
const STRING16: u8 = 0x12;
const STRING32: u8 = 0x13;
const ARRAY8: u8 = 0x14;
const ARRAY16: u8 = 0x15;
const ARRAY32: u8 = 0x16;
const OBJECT8: u8 = 0x17;
const OBJECT16: u8 = 0x18;
const OBJECT32: u8 = 0x19;
const OBJECT_ID8: u8 = 0x1a;
const OBJECT_ID16: u8 = 0x1b;
const OBJECT_ID32: u8 = 0x1c;
const LONG64P: u8 = 0x20;
const LONG64N: u8 = 0x21;
const OBJREF8: u8 = 0x22;
const OBJREF16: u8 = 0x23;
const OBJREF32: u8 = 0x24;
const REF: u8 = 0x25;
const STRING64: u8 = 0x26;

/// Nesting deeper than this is refused when reading (PHP recurses without a
/// limit and exhausts its stack eventually). Twice `json_decode()`'s default
/// depth (512), so a document PHP decoded from JSON fits with room for what
/// wraps it; a value this deep takes about 1 MiB of stack to read in a
/// release build, and as much again to walk, well within a worker's 8 MiB.
pub const MAX_DEPTH: usize = 1024;

/// What a value counts towards [`expansion_budget`] for itself, besides the
/// bytes of its strings (roughly what one takes in memory).
pub const NODE_COST: u64 = 16;

/// The least [`expansion_budget`] of any input: 16 MiB.
pub const MIN_EXPANSION: u64 = 16 << 20;

/// How many times its own length an input may expand to, above
/// [`MIN_EXPANSION`].
pub const EXPANSION_RATIO: u64 = 64;

/// How large the value read from `input_len` bytes may be, every value
/// counted [`NODE_COST`] plus the bytes of its strings, with each
/// back-reference and string table index counted as a full copy (what
/// walking the value, converting or encoding it, costs). More is
/// [`Error::Unsupported`].
pub fn expansion_budget(input_len: usize) -> u64 {
    (input_len as u64).saturating_mul(EXPANSION_RATIO).max(MIN_EXPANSION)
}

// ---------------------------------------------------------------------------
// igbinary_serialize
// ---------------------------------------------------------------------------

/// `igbinary_serialize($value)`.
pub fn serialize<X: Extension>(value: &Value<X>) -> Vec<u8> {
    let mut s = Serializer {
        out: Vec::with_capacity(512),
        strings: HashMap::with_capacity_and_hasher(32, Default::default()),
        references: 0,
        empty_array: None,
    };
    s.out.extend_from_slice(&[0, 0, 0, 2]);
    s.value(value, Borrowed);
    s.out
}

/// A string of the table: borrowed from the value being serialized, or
/// owned when it comes from a temporary (an extension's array form).
/// Hashes and compares as its bytes, so the table is queried with `&[u8]`.
enum Entry<'v> {
    Borrowed(&'v [u8]),
    Owned(Str),
}

impl Entry<'_> {
    fn bytes(&self) -> &[u8] {
        match self {
            Entry::Borrowed(b) => b,
            Entry::Owned(s) => s.as_bytes(),
        }
    }
}

impl PartialEq for Entry<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes() == other.bytes()
    }
}

impl Eq for Entry<'_> {}

impl std::hash::Hash for Entry<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.bytes().hash(state);
    }
}

impl std::borrow::Borrow<[u8]> for Entry<'_> {
    fn borrow(&self) -> &[u8] {
        self.bytes()
    }
}

/// How a string of a value of lifetime `'x` enters a table of lifetime `'v`.
trait Keep<'x, 'v>: Copy {
    fn keep(self, s: &'x [u8]) -> Entry<'v>;
}

/// The value outlives the table: strings are borrowed.
#[derive(Clone, Copy)]
struct Borrowed;

impl<'x: 'v, 'v> Keep<'x, 'v> for Borrowed {
    fn keep(self, s: &'x [u8]) -> Entry<'v> {
        Entry::Borrowed(s)
    }
}

/// A temporary: strings are copied.
#[derive(Clone, Copy)]
struct Owned;

impl<'v> Keep<'_, 'v> for Owned {
    fn keep(self, s: &[u8]) -> Entry<'v> {
        Entry::Owned(Str::copy_from(s))
    }
}

struct Serializer<'v> {
    out: Vec<u8>,
    /// The string table: each non-empty string's index.
    strings: HashMap<Entry<'v>, u32, foldhash::fast::RandomState>,
    /// Reference ids handed out (arrays and objects, in pre-order).
    references: u32,
    /// The id of the shared empty array, once written.
    empty_array: Option<u32>,
}

impl<'v> Serializer<'v> {
    fn sized(&mut self, n: u64, t8: u8, t16: u8, t32: u8) {
        if n <= 0xff {
            self.out.extend_from_slice(&[t8, n as u8]);
        } else if n <= 0xffff {
            self.out.push(t16);
            self.out.extend_from_slice(&(n as u16).to_be_bytes());
        } else {
            self.out.push(t32);
            self.out.extend_from_slice(&(n as u32).to_be_bytes());
        }
    }

    fn long(&mut self, i: i64) {
        let (m, p) = (i.unsigned_abs(), i >= 0);
        if m <= 0xffff_ffff {
            if p { self.sized(m, LONG8P, LONG16P, LONG32P) } else { self.sized(m, LONG8N, LONG16N, LONG32N) }
        } else {
            self.out.push(if p { LONG64P } else { LONG64N });
            self.out.extend_from_slice(&m.to_be_bytes());
        }
    }

    /// `igbinary_serialize_string`: the empty string, an index into the
    /// table, or the bytes (which join the table).
    fn string<'x, K: Keep<'x, 'v>>(&mut self, s: &'x [u8], keep: K) {
        if s.is_empty() {
            self.out.push(STRING_EMPTY);
            return;
        }
        // One hash per string, found or added.
        let next = self.strings.len() as u32;
        match self.strings.entry(keep.keep(s)) {
            std::collections::hash_map::Entry::Occupied(e) => {
                let id = *e.get();
                self.sized(u64::from(id), STRING_ID8, STRING_ID16, STRING_ID32);
            }
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(next);
                self.chararray(s, STRING8, STRING16, STRING32);
            }
        }
    }

    fn chararray(&mut self, s: &[u8], t8: u8, t16: u8, t32: u8) {
        self.sized(s.len() as u64, t8, t16, t32);
        self.out.extend_from_slice(s);
    }

    fn value<'x, X: Extension, K: Keep<'x, 'v>>(&mut self, value: &'x Value<X>, keep: K) {
        match value {
            Value::Null => self.out.push(NULL),
            Value::Bool(b) => self.out.push(if *b { TRUE } else { FALSE }),
            Value::Int(i) => self.long(*i),
            Value::Float(f) => {
                self.out.push(DOUBLE);
                self.out.extend_from_slice(&f.to_bits().to_be_bytes());
            }
            Value::Str(s) => self.string(s.as_bytes(), keep),
            Value::Array(a) => self.array(a, keep),
            Value::Ext(x) => self.array(&x.to_array(), Owned),
            Value::Object(props) => {
                self.references += 1;
                const STD_CLASS: &[u8] = b"stdClass";
                match self.strings.get(STD_CLASS) {
                    Some(&id) => self.sized(u64::from(id), OBJECT_ID8, OBJECT_ID16, OBJECT_ID32),
                    None => {
                        let id = self.strings.len() as u32;
                        self.strings.insert(Entry::Borrowed(STD_CLASS), id);
                        self.chararray(STD_CLASS, OBJECT8, OBJECT16, OBJECT32);
                    }
                }
                self.entries(props, keep);
            }
        }
    }

    fn array<'x, X: Extension, K: Keep<'x, 'v>>(&mut self, a: &'x Array<X>, keep: K) {
        if a.is_empty() {
            if let Some(id) = self.empty_array {
                self.sized(u64::from(id), REF8, REF16, REF32);
                return;
            }
            self.empty_array = Some(self.references);
        }
        self.references += 1;
        self.entries(a, keep);
    }

    fn entries<'x, X: Extension, K: Keep<'x, 'v>>(&mut self, a: &'x Array<X>, keep: K) {
        self.sized(a.len() as u64, ARRAY8, ARRAY16, ARRAY32);
        for (k, v) in a.iter() {
            match k {
                KeyRef::Int(i) => self.long(i),
                KeyRef::Str(s) => self.string(s, keep),
            }
            self.value(v, keep);
        }
    }
}

// ---------------------------------------------------------------------------
// igbinary_unserialize
// ---------------------------------------------------------------------------

/// Why `igbinary_unserialize()` failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Empty input: PHP returns `false` without a warning.
    Empty,
    /// PHP returns `null` after this warning.
    Invalid(String),
    /// Data PHP reads into something [`Value`] cannot hold: objects of other
    /// classes, recursive structures, or nesting deeper than [`MAX_DEPTH`].
    Unsupported(&'static str),
}

impl Error {
    /// The PHP class of the failure (`igbinary_unserialize` warns, it never throws).
    pub fn php_class(&self) -> &'static str {
        "Error"
    }
}

impl fmt::Display for Error {
    /// Writes the warning PHP emits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Empty => f.write_str("igbinary_unserialize(): empty input"),
            Error::Invalid(warning) => f.write_str(warning),
            Error::Unsupported(what) => write!(f, "igbinary_unserialize(): unsupported data: {what}"),
        }
    }
}

impl std::error::Error for Error {}

/// `igbinary_unserialize($data)`. Strings longer than an inline string
/// share `input`'s buffer.
pub fn unserialize(input: &Bytes) -> Result<Value, Error> {
    if input.is_empty() {
        return Err(Error::Empty);
    }
    header(input)?;
    Unserializer::new(input).run()
}

/// `igbinary_unserialize_header`.
fn header(b: &[u8]) -> Result<(), Error> {
    if b.len() < 5 {
        return Err(Error::Invalid(format!(
            "igbinary_unserialize_header: expected at least 5 bytes of data, got {} byte(s)",
            b.len()
        )));
    }
    let version = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    if version == 1 || version == 2 {
        return Ok(());
    }
    // C `isprint` in the C locale.
    if b[..4].iter().any(|&c| !(0x20..0x7f).contains(&c)) {
        let hint = if version != 0 && version & 0xff00_0000 == version { " (wrong endianness?)" } else { "" };
        return Err(Error::Invalid(format!(
            "igbinary_unserialize_header: unsupported version: {version}, should be 1 or 2{hint}"
        )));
    }
    let mut shown = String::new();
    for &c in &b[..4] {
        if c == b'"' || c == b'\\' {
            shown.push('\\');
        }
        shown.push(char::from(c));
    }
    Err(Error::Invalid(format!(
        "igbinary_unserialize_header: unsupported version: \"{shown}\"..., should begin with a binary version header of \"\\x00\\x00\\x00\\x01\" or \"\\x00\\x00\\x00\\x02\""
    )))
}

/// A slot of the reference table.
enum Slot {
    /// A container still being read.
    Open,
    /// A container read, or a scalar that follows a `REF` marker: a
    /// back-reference is a clone (an array clone shares its elements, as
    /// the engine's back-references share the instance).
    Value {
        value: Value,
        /// What it counts towards the expansion budget.
        size: u64,
        /// The array levels it holds (0 for a scalar).
        height: usize,
    },
}

struct Unserializer<'a> {
    input: &'a Bytes,
    pos: usize,
    /// The string table, in the order the strings were read.
    strings: Vec<Str>,
    references: Vec<Slot>,
    depth: usize,
    /// The deepest level the value being read reaches, back-references
    /// included.
    deepest: usize,
    /// What the value read so far counts (see [`expansion_budget`]).
    expanded: u64,
    budget: u64,
    /// Array entries room may still be reserved for ahead of reading them.
    reservable: usize,
}

fn invalid<T>(message: impl Into<String>) -> Result<T, Error> {
    Err(Error::Invalid(message.into()))
}

/// `{func}: end-of-data`, out of the readers' way.
#[cold]
#[inline(never)]
fn end_of_data(func: &str) -> Error {
    Error::Invalid(format!("{func}: end-of-data"))
}

impl<'a> Unserializer<'a> {
    fn new(input: &'a Bytes) -> Self {
        Unserializer {
            input,
            pos: 4,
            // Room for what typical data holds, without growing.
            strings: Vec::with_capacity((input.len() / 16).min(256)),
            references: Vec::with_capacity((input.len() / 32).min(64)),
            depth: 0,
            deepest: 0,
            expanded: 0,
            budget: expansion_budget(input.len()),
            reservable: input.len(),
        }
    }

    /// Counts `units` towards the expansion budget.
    #[inline(always)]
    fn charge(&mut self, units: u64) -> Result<(), Error> {
        self.expanded = self.expanded.saturating_add(units);
        if self.expanded > self.budget {
            return Err(Error::Unsupported("data that expands beyond igbinary::expansion_budget"));
        }
        Ok(())
    }

    /// Room to reserve for `n` entries: no more, over the whole input, than
    /// its length (each entry takes at least a byte).
    #[inline(always)]
    fn reserve(&mut self, n: usize) -> usize {
        let n = n.min(self.reservable);
        self.reservable -= n;
        n
    }

    fn run(&mut self) -> Result<Value, Error> {
        let value = self.value()?;
        if self.pos < self.input.len() {
            return invalid("igbinary_unserialize: received more data to unserialize than expected");
        }
        Ok(value)
    }

    fn remaining(&self) -> usize {
        self.input.len() - self.pos
    }

    /// An unsigned big-endian number of `n` (1, 2, 4 or 8) bytes, or
    /// `end-of-data` from `func`. Inlined, so `n` is a constant at each use.
    #[inline(always)]
    fn uint(&mut self, n: usize, func: &str) -> Result<u64, Error> {
        let Some(b) = self.input.get(self.pos..self.pos + n) else { return Err(end_of_data(func)) };
        let v = match *b {
            [a] => u64::from(a),
            [a, b] => u64::from(u16::from_be_bytes([a, b])),
            [a, b, c, d] => u64::from(u32::from_be_bytes([a, b, c, d])),
            [a, b, c, d, e, f, g, h] => u64::from_be_bytes([a, b, c, d, e, f, g, h]),
            _ => unreachable!("integers are 1, 2, 4 or 8 bytes"),
        };
        self.pos += n;
        Ok(v)
    }

    #[inline(always)]
    fn byte(&mut self, func: &str) -> Result<u8, Error> {
        match self.input.get(self.pos) {
            Some(&b) => {
                self.pos += 1;
                Ok(b)
            }
            None => Err(end_of_data(func)),
        }
    }

    /// An integer of type `t` (one of the `LONG*` types).
    #[inline(always)]
    fn long(&mut self, t: u8) -> Result<i64, Error> {
        const F: &str = "igbinary_unserialize_long";
        let m = match t {
            LONG8P | LONG8N => self.uint(1, F)?,
            LONG16P | LONG16N => self.uint(2, F)?,
            LONG32P | LONG32N => self.uint(4, F)?,
            _ => self.uint(8, F)?,
        };
        Ok(if matches!(t, LONG8P | LONG16P | LONG32P | LONG64P) { m as i64 } else { (m as i64).wrapping_neg() })
    }

    /// `igbinary_unserialize_chararray`: a new string of type `t` (a
    /// `STRING*` or `OBJECT*` type), added to the table.
    fn chararray(&mut self, t: u8) -> Result<Str, Error> {
        const F: &str = "igbinary_unserialize_chararray";
        let len = match t {
            STRING8 | OBJECT8 => self.uint(1, F)?,
            STRING16 | OBJECT16 => self.uint(2, F)?,
            STRING32 | OBJECT32 => self.uint(4, F)?,
            _ => self.uint(8, F)?,
        };
        if (self.remaining() as u64) < len {
            return Err(end_of_data(F));
        }
        self.charge(len)?;
        let (start, end) = (self.pos, self.pos + len as usize);
        self.pos = end;
        let s = Str::share(self.input, start..end);
        self.strings.push(s.clone());
        Ok(s)
    }

    /// `igbinary_unserialize_string`: the string at an index of `n` bytes.
    #[inline(always)]
    fn string_id(&mut self, n: usize) -> Result<Str, Error> {
        let id = self.uint(n, "igbinary_unserialize_string")? as usize;
        match self.strings.get(id) {
            Some(s) => {
                let s = s.clone();
                self.charge(s.len() as u64)?;
                Ok(s)
            }
            None => invalid("igbinary_unserialize_string: string index is out-of-bounds"),
        }
    }

    /// A string of any of the string types, or `None` if `t` is not one.
    #[inline(always)]
    fn any_string(&mut self, t: u8) -> Result<Option<Str>, Error> {
        Ok(Some(match t {
            STRING_ID8 => self.string_id(1)?,
            STRING_ID16 => self.string_id(2)?,
            STRING_ID32 => self.string_id(4)?,
            STRING8 | STRING16 | STRING32 | STRING64 => self.chararray(t)?,
            STRING_EMPTY => Str::EMPTY,
            _ => return Ok(None),
        }))
    }

    /// Opens a reference slot for a container (or a referenced scalar).
    fn open(&mut self) -> usize {
        self.references.push(Slot::Open);
        self.references.len() - 1
    }

    /// Closes a slot, keeping its value for back-references with what it
    /// counted (since `start`) and its height.
    fn close(&mut self, id: usize, value: &Value, start: u64, height: usize) {
        self.references[id] = Slot::Value { value: value.clone(), size: self.expanded - start, height };
    }

    /// `igbinary_unserialize_ref`: a copy of the value at a reference id of `n` bytes.
    fn back_reference(&mut self, n: usize) -> Result<Value, Error> {
        let id = self.uint(n, "igbinary_unserialize_ref")? as usize;
        match self.references.get(id) {
            None => invalid(format!("igbinary_unserialize_ref: invalid reference {id} >= {}", self.references.len())),
            Some(Slot::Open) => Err(Error::Unsupported("a reference to a container that is still being read")),
            Some(&Slot::Value { ref value, size, height }) => {
                let deepest = self.depth + height;
                if deepest > MAX_DEPTH {
                    return Err(Error::Unsupported("nesting deeper than igbinary::MAX_DEPTH"));
                }
                self.deepest = self.deepest.max(deepest);
                let value = value.clone();
                self.charge(size)?;
                Ok(value)
            }
        }
    }

    /// `igbinary_unserialize_zval`.
    fn value(&mut self) -> Result<Value, Error> {
        let mut v = Value::Null;
        self.value_into(&mut v)?;
        Ok(v)
    }

    /// `igbinary_unserialize_zval` into `slot`: the value is written where
    /// it is kept, not returned through the caller's stack (an inline
    /// string is written in pieces, and reading it back whole right after
    /// stalls).
    fn value_into(&mut self, slot: &mut Value) -> Result<(), Error> {
        let t = self.byte("igbinary_unserialize_zval")?;
        *slot = self.value_of(t)?;
        Ok(())
    }

    /// The value of type `t` (its type byte read).
    #[inline(always)]
    fn value_of(&mut self, t: u8) -> Result<Value, Error> {
        self.charge(NODE_COST)?;
        Ok(match t {
            STRING_ID8 => Value::Str(self.string_id(1)?),
            STRING_ID16 => Value::Str(self.string_id(2)?),
            ARRAY8 => self.array(1)?,
            NULL => Value::Null,
            FALSE => Value::Bool(false),
            TRUE => Value::Bool(true),
            LONG8P | LONG8N | LONG16P | LONG16N | LONG32P | LONG32N | LONG64P | LONG64N => Value::Int(self.long(t)?),
            STRING_EMPTY => Value::Str(Str::EMPTY),
            STRING8 | STRING16 | STRING32 | STRING64 => Value::Str(self.chararray(t)?),
            _ => self.value_of_rare(t)?,
        })
    }

    /// The types [`Self::value_of`] does not inline.
    #[inline(never)]
    fn value_of_rare(&mut self, t: u8) -> Result<Value, Error> {
        match t {
            STRING_ID32 => Ok(Value::Str(self.string_id(4)?)),
            DOUBLE => {
                let bits = self.uint(8, "igbinary_unserialize_double")?;
                Ok(Value::Float(f64::from_bits(bits)))
            }
            ARRAY16 => self.array(2),
            ARRAY32 => self.array(4),
            REF8 | OBJREF8 => self.back_reference(1),
            REF16 | OBJREF16 => self.back_reference(2),
            REF32 | OBJREF32 => self.back_reference(4),
            REF => self.referenced(),
            OBJECT8 | OBJECT16 | OBJECT32 | OBJECT_ID8 | OBJECT_ID16 | OBJECT_ID32 => self.object(t),
            _ => invalid(format!("igbinary_unserialize_zval: unknown type '{t:02x}', position {}", self.pos)),
        }
    }

    /// The value after a `REF` marker: a scalar gets a reference slot too
    /// (a container has one already). Markers that follow one another are
    /// read as one, in a loop.
    fn referenced(&mut self) -> Result<Value, Error> {
        let mut t = self.byte("igbinary_unserialize_zval")?;
        let mut markers = 1;
        while t == REF {
            markers += 1;
            if markers > MAX_DEPTH {
                return Err(Error::Unsupported("a chain of references longer than igbinary::MAX_DEPTH"));
            }
            t = self.byte("igbinary_unserialize_zval")?;
        }
        let start = self.expanded;
        let v = self.value_of(t)?;
        let container = matches!(
            t,
            ARRAY8 | ARRAY16 | ARRAY32 | OBJECT8 | OBJECT16 | OBJECT32 | OBJECT_ID8 | OBJECT_ID16 | OBJECT_ID32
        );
        let reference = matches!(t, REF8 | REF16 | REF32 | OBJREF8 | OBJREF16 | OBJREF32);
        if !container && !reference {
            let id = self.open();
            self.close(id, &v, start, 0);
        }
        Ok(v)
    }

    /// Reads a container's entries with `read`, from the start of its
    /// count (its type byte counted): the value, what it counted, and its height.
    #[inline(always)]
    fn container(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<Value, Error>,
    ) -> Result<(Value, u64, usize), Error> {
        let start = self.expanded - NODE_COST;
        let outer = std::mem::replace(&mut self.deepest, self.depth);
        let v = read(self)?;
        let height = self.deepest - self.depth;
        self.deepest = self.deepest.max(outer);
        Ok((v, start, height))
    }

    /// An array with a count of `n` bytes, which gets a reference slot.
    fn array(&mut self, n: usize) -> Result<Value, Error> {
        let id = self.open();
        let (a, start, height) = self.container(|s| Ok(Value::Array(s.entries(n, false)?)))?;
        self.close(id, &a, start, height);
        Ok(a)
    }

    /// A `stdClass` object of type `t`.
    #[cold]
    fn object(&mut self, t: u8) -> Result<Value, Error> {
        let start = self.expanded - NODE_COST;
        let class = match t {
            OBJECT8 | OBJECT16 | OBJECT32 => self.chararray(t)?,
            OBJECT_ID8 => self.string_id(1)?,
            OBJECT_ID16 => self.string_id(2)?,
            _ => self.string_id(4)?,
        };
        let id = self.open();
        let outer = std::mem::replace(&mut self.deepest, self.depth);
        let inner = self.byte("igbinary_unserialize_object")?;
        let n = match inner {
            ARRAY8 => 1,
            ARRAY16 => 2,
            ARRAY32 => 4,
            _ => {
                return invalid(format!(
                    "igbinary_unserialize_object: unknown object inner type '{inner:02x}', position {}",
                    self.pos
                ));
            }
        };
        let props = self.entries(n, true)?;
        if !class.eq_ignore_ascii_case(b"stdClass") {
            return Err(Error::Unsupported("an object of a class other than stdClass"));
        }
        let height = self.deepest - self.depth;
        self.deepest = self.deepest.max(outer);
        let o = Value::Object(props);
        self.close(id, &o, start, height);
        Ok(o)
    }

    /// `igbinary_unserialize_array` after its type byte: a count of `size`
    /// bytes, then pairs. Object properties keep integer keys as strings.
    fn entries(&mut self, size: usize, object: bool) -> Result<Array, Error> {
        let n = match size {
            1 => self.uint(1, "igbinary_unserialize_array")?,
            2 => self.uint(2, "igbinary_unserialize_array")?,
            _ => self.uint(4, "igbinary_unserialize_array")?,
        } as usize;
        if self.remaining() < n {
            return invalid(format!(
                "igbinary_unserialize_array: data size {} smaller that requested array length {n}.",
                self.remaining()
            ));
        }
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::Unsupported("nesting deeper than igbinary::MAX_DEPTH"));
        }
        self.deepest = self.deepest.max(self.depth);
        let array = self.pairs(n, object)?;
        self.depth -= 1;
        Ok(array)
    }

    /// The `n` pairs of an array, each assigned in order (a repeated key
    /// keeps its place). Each array's entries go straight into a vector of
    /// the size the count gives: a list (keys `0, 1, 2, ...` in order) into
    /// one of values, as a packed array stores them.
    fn pairs(&mut self, n: usize, object: bool) -> Result<Array, Error> {
        let mut left = n;
        let mut list: Vec<Value> = Vec::new();
        let first = loop {
            if left == 0 {
                return Ok(if list.is_empty() { Array::new() } else { Array::from_list(list) });
            }
            left -= 1;
            match self.key(object)? {
                None => {}
                Some(ArrayKey::Int(i)) if i as u64 == list.len() as u64 => {
                    if list.capacity() == 0 {
                        let room = self.reserve(left + 1);
                        list.reserve_exact(room);
                    }
                    list.push(Value::Null);
                    let slot = list.last_mut().expect("pushed");
                    self.value_into(slot)?;
                }
                Some(key) => break key,
            }
        };
        let mut pairs = Vec::with_capacity(list.len() + self.reserve(left + 1));
        pairs.extend(list.into_iter().enumerate().map(|(i, v)| (ArrayKey::Int(i as i64), v)));
        pairs.push((first, Value::Null));
        self.value_into(&mut pairs.last_mut().expect("pushed").1)?;
        for _ in 0..left {
            if let Some(key) = self.key(object)? {
                pairs.push((key, Value::Null));
                self.value_into(&mut pairs.last_mut().expect("pushed").1)?;
            }
        }
        Ok(Array::from_pairs(pairs))
    }

    /// A key of an array, or `None` for a `NULL` key (the pair is skipped
    /// and has no value). Object properties keep integer keys as strings.
    #[inline(always)]
    fn key(&mut self, object: bool) -> Result<Option<ArrayKey>, Error> {
        let kt = self.byte("igbinary_unserialize_array")?;
        Ok(Some(match kt {
            STRING_ID8 => ArrayKey::Str(self.string_id(1)?),
            NULL => return Ok(None),
            LONG8P | LONG8N | LONG16P | LONG16N | LONG32P | LONG32N | LONG64P | LONG64N => {
                let i = self.long(kt)?;
                if object { ArrayKey::Str(Str::from(i.to_string())) } else { ArrayKey::Int(i) }
            }
            _ => match self.any_string(kt)? {
                Some(s) => ArrayKey::Str(s),
                None => {
                    return invalid(format!(
                        "igbinary_unserialize_array: unknown key type '{kt:02x}', position {}",
                        self.pos
                    ));
                }
            },
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Never;
    use serde_json::json;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn back_references_read_the_container_again() {
        // [['s' => <30 bytes>, 'e' => []], <ref 1>, <ref 2: the empty array>]
        let mut b = vec![0, 0, 0, 2, 0x14, 3, 0x06, 0, 0x14, 2, 0x11, 1, b's', 0x11, 30];
        b.extend_from_slice(b"abcdefghijklmnopqrstuvwxyz0123");
        b.extend_from_slice(&[0x11, 1, b'e', 0x14, 0, 0x06, 1, 0x01, 1, 0x06, 2, 0x01, 2]);
        let inner = json!({"s": "abcdefghijklmnopqrstuvwxyz0123", "e": []});
        assert_eq!(unserialize(&Bytes::from(b)).unwrap().to_json(), json!([inner, inner, []]));
        // A reference to a container still being read.
        let b = Bytes::from_static(&[0, 0, 0, 2, 0x14, 1, 0x06, 0, 0x01, 0]);
        assert!(matches!(unserialize(&b), Err(Error::Unsupported(_))));
    }

    fn ser(j: serde_json::Value) -> String {
        hex(&serialize(&Value::<Never>::from_json(&j)))
    }

    #[test]
    fn serializes_like_the_extension() {
        assert_eq!(ser(json!(null)), "0000000200");
        assert_eq!(ser(json!(-257)), "00000002090101");
        assert_eq!(ser(json!(4294967296i64)), "00000002200000000100000000");
        assert_eq!(hex(&serialize(&Value::<Never>::Int(i64::MIN))), "00000002218000000000000000");
        assert_eq!(ser(json!(1.5)), "000000020c3ff8000000000000");
        assert_eq!(
            ser(json!({"a": 1, "b": "a", "c": "abc", "abc": "b"})),
            "00000002140411016106011101620e0011016311036162630e030e01"
        );
        assert_eq!(
            ser(json!([[], [], {"a": []}, {}])),
            "000000021404060014000601010106021401110161010106031708737464436c6173731400"
        );
        assert_eq!(ser(json!({"": 1, "x": ""})), "0000000214020d06011101780d");
    }

    #[test]
    fn round_trips_and_reads_back_references() {
        let b = Bytes::from(serialize(&Value::<Never>::from_json(&json!([{"k": [1, 2]}, [], [], "k", {}]))));
        assert_eq!(serialize(&unserialize(&b).unwrap()), b.as_ref());
        // [$a, $a] with $a = [1, 2]: the second is a back-reference.
        let shared = Bytes::from_static(
            b"\x00\x00\x00\x02\x14\x02\x06\x00\x14\x02\x06\x00\x06\x01\x06\x01\x06\x02\x06\x01\x01\x01",
        );
        assert_eq!(unserialize(&shared).unwrap().to_json(), json!([[1, 2], [1, 2]]));
        let reference = Bytes::from_static(b"\x00\x00\x00\x02\x14\x02\x06\x00\x25\x06\x01\x06\x01\x25\x01\x01");
        assert_eq!(unserialize(&reference).unwrap().to_json(), json!([1, 1]));
    }

    #[test]
    fn errors_like_the_extension() {
        let err = |b: &'static [u8]| match unserialize(&Bytes::from_static(b)) {
            Err(Error::Invalid(m)) => m,
            other => panic!("{other:?}"),
        };
        assert_eq!(unserialize(&Bytes::new()), Err(Error::Empty));
        assert_eq!(
            err(b"\x00\x00\x00\x02"),
            "igbinary_unserialize_header: expected at least 5 bytes of data, got 4 byte(s)"
        );
        assert_eq!(
            err(b"\x00\x00\x00\x03\x00"),
            "igbinary_unserialize_header: unsupported version: 3, should be 1 or 2"
        );
        assert_eq!(err(b"\x00\x00\x00\x02\xff"), "igbinary_unserialize_zval: unknown type 'ff', position 5");
        assert_eq!(
            err(b"\x00\x00\x00\x02\x14\x05\x06\x00"),
            "igbinary_unserialize_array: data size 2 smaller that requested array length 5."
        );
        assert_eq!(err(b"\x00\x00\x00\x02\x01\x00"), "igbinary_unserialize_ref: invalid reference 0 >= 0");
        assert!(matches!(
            unserialize(&Bytes::from_static(b"\x00\x00\x00\x02\x14\x01\x06\x00\x01\x00")),
            Err(Error::Unsupported(_))
        ));
    }

    /// Reads `b` on a thread with a stack of `stack` bytes.
    fn read_on(stack: usize, b: Vec<u8>) -> Result<Value, Error> {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn(move || unserialize(&Bytes::from(b)))
            .unwrap()
            .join()
            .expect("no stack overflow")
    }

    const HEADER: [u8; 4] = [0, 0, 0, 2];

    /// `ARRAY32` of `n` entries.
    fn array32(b: &mut Vec<u8>, n: u32) {
        b.push(ARRAY32);
        b.extend_from_slice(&n.to_be_bytes());
    }

    /// `REF32` to slot `id`.
    fn ref32(b: &mut Vec<u8>, id: u32) {
        b.push(REF32);
        b.extend_from_slice(&id.to_be_bytes());
    }

    #[test]
    fn ref_markers_read_in_a_loop() {
        // A few markers in a row read as one, with one slot for the scalar.
        let mut b = HEADER.to_vec();
        b.extend_from_slice(&[ARRAY8, 2, LONG8P, 0, REF, REF, REF, LONG8P, 7, LONG8P, 1, REF8, 1]);
        assert_eq!(unserialize(&Bytes::from(b)).unwrap().to_json(), json!([7, 7]));
        // A long chain is refused without recursing, even on a small stack.
        let mut b = HEADER.to_vec();
        b.extend(std::iter::repeat_n(REF, 200_000));
        b.extend_from_slice(&[LONG8P, 1]);
        assert!(matches!(read_on(64 << 10, b), Err(Error::Unsupported(_))));
        let mut b = HEADER.to_vec();
        b.extend(std::iter::repeat_n(REF, MAX_DEPTH - 1));
        b.extend_from_slice(&[LONG8P, 1]);
        assert_eq!(read_on(64 << 10, b), Ok(Value::Int(1)));
    }

    /// `levels` arrays, each holding the one before twice (by
    /// back-reference): the last expands to `2^levels` integers.
    fn doubling(levels: u32) -> Vec<u8> {
        let mut b = HEADER.to_vec();
        array32(&mut b, levels);
        b.extend_from_slice(&[LONG8P, 0, ARRAY8, 2, LONG8P, 0, LONG8P, 1, LONG8P, 1, LONG8P, 1]);
        for level in 1..levels {
            b.push(LONG32P);
            b.extend_from_slice(&level.to_be_bytes());
            b.extend_from_slice(&[ARRAY8, 2, LONG8P, 0]);
            ref32(&mut b, level);
            b.extend_from_slice(&[LONG8P, 1]);
            ref32(&mut b, level);
        }
        b
    }

    #[test]
    fn expansion_through_back_references_is_bounded() {
        let v = unserialize(&Bytes::from(doubling(10))).unwrap();
        assert_eq!(v.to_json()[9][1][1][1][1][1][1][1][1][1][0], json!(1));
        for levels in [24, 40, 64] {
            let started = std::time::Instant::now();
            let read = unserialize(&Bytes::from(doubling(levels)));
            assert!(matches!(read, Err(Error::Unsupported(_))), "{levels}: {read:?}");
            assert!(started.elapsed() < std::time::Duration::from_secs(1));
        }
        // A string repeated by its table index counts its bytes each time.
        let mut b = HEADER.to_vec();
        let n = (MIN_EXPANSION / 4096) as u32 + 1;
        array32(&mut b, n);
        b.extend_from_slice(&[LONG8P, 0, STRING16, 0x10, 0x00]);
        b.extend(std::iter::repeat_n(b'x', 4096));
        for i in 1..n {
            b.push(LONG32P);
            b.extend_from_slice(&i.to_be_bytes());
            b.extend_from_slice(&[STRING_ID8, 0]);
        }
        assert!(matches!(unserialize(&Bytes::from(b)), Err(Error::Unsupported(_))));
    }

    /// `levels` nested lists around `inner`.
    fn nested(b: &mut Vec<u8>, levels: usize, inner: &[u8]) {
        for _ in 0..levels {
            b.extend_from_slice(&[ARRAY8, 1, LONG8P, 0]);
        }
        b.extend_from_slice(inner);
    }

    #[test]
    fn back_references_count_towards_the_depth() {
        // [<a levels deep>, <b levels deep around a back-reference to the first>]
        let shape = |a: usize, b_levels: usize| {
            let mut b = HEADER.to_vec();
            b.extend_from_slice(&[ARRAY8, 2, LONG8P, 0]);
            nested(&mut b, a, &[NULL]);
            b.extend_from_slice(&[LONG8P, 1]);
            let mut back = Vec::new();
            ref32(&mut back, 1);
            nested(&mut b, b_levels, &back);
            b
        };
        let stack = 256 << 20;
        let plain = |levels: usize| {
            let mut b = HEADER.to_vec();
            nested(&mut b, levels, &[NULL]);
            b
        };
        assert!(read_on(stack, plain(MAX_DEPTH)).is_ok());
        assert!(matches!(read_on(stack, plain(MAX_DEPTH + 1)), Err(Error::Unsupported(_))));
        assert!(read_on(stack, shape(500, 500)).is_ok());
        assert!(matches!(read_on(stack, shape(520, 520)), Err(Error::Unsupported(_))));
        // Each copy deeper than the last: refused before it is read twice.
        let mut b = HEADER.to_vec();
        let copies = 8u32;
        array32(&mut b, copies);
        let mut first_slot = 1;
        for i in 0..copies {
            b.push(LONG32P);
            b.extend_from_slice(&i.to_be_bytes());
            let inner = if i == 0 {
                vec![NULL]
            } else {
                let mut r = Vec::new();
                ref32(&mut r, first_slot);
                r
            };
            nested(&mut b, 300, &inner);
            if i > 0 {
                first_slot += 300;
            }
        }
        assert!(matches!(read_on(stack, b), Err(Error::Unsupported(_))));
    }

    /// Nested lists, each declaring as many entries as bytes remain after
    /// its count: invalid, as the data ends long before.
    pub(crate) fn overcounted(levels: usize) -> Vec<u8> {
        let mut b = HEADER.to_vec();
        let end = b.len() + levels * 7;
        for _ in 0..levels {
            b.push(ARRAY32);
            let remaining = end - (b.len() + 4);
            b.extend_from_slice(&(remaining as u32).to_be_bytes());
            b.extend_from_slice(&[LONG8P, 0]);
        }
        b
    }

    #[test]
    fn reserved_room_is_bounded_by_the_input() {
        let b = Bytes::from(overcounted(1000));
        let (read, reservable) = std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || {
                let mut u = Unserializer::new(&b);
                (u.run(), u.reservable)
            })
            .unwrap()
            .join()
            .unwrap();
        assert!(matches!(read, Err(Error::Invalid(ref m)) if m.ends_with("end-of-data")), "{read:?}");
        // The room reserved ran out: no more than the input's length in entries.
        assert_eq!(reservable, 0);
    }
}
