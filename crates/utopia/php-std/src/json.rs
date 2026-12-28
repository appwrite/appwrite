//! `json_encode`, `json_decode`, `json_validate`, `json_last_error` and
//! `json_last_error_msg`, as PHP 8.5's `ext/json` implements them.
//!
//! | PHP | Rust |
//! |---|---|
//! | `json_encode($v, $flags, $depth)` | [`encode`] ([`Value`]), [`to_vec`] and [`to_string`] (`serde::Serialize`) |
//! | `json_decode($s, $assoc, $depth, $flags)` | [`decode`] ([`Value`]), [`decode_value`] (`serde_json::Value`, `$assoc = true`) |
//! | `json_validate($s, $depth, $flags)` | [`validate`] |
//! | `json_last_error()`, `json_last_error_msg()` | [`ErrorCode::code`], [`ErrorCode::message`] of the returned error |
//! | `JSON_*` constants | [`Flags`] |
//! | `JsonException` / `ValueError` | [`Error`] ([`Error::php_class`]) |
//!
//! There is no global "last error": each call returns its error. PHP's
//! `json_last_error()` after a call without `JSON_THROW_ON_ERROR` is the
//! code of the returned error (`0` on success).
//!
//! Faithful details: floats print with `serialize_precision = -1`
//! ([`crate::number::serialize`]); strings are validated as UTF-8 exactly
//! like PHP (`php_next_utf8_char` when encoding, the scanner's byte ranges
//! when decoding, so `JSON_INVALID_UTF8_SUBSTITUTE` replaces the same byte
//! runs); errors follow PHP's precedence (the first error in input order when
//! decoding, the last one recorded when encoding); the decoder reports the
//! same error as PHP's bison parser when nesting exhausts its 10000-entry
//! stack, and never recurses.
//!
//! Objects other than `stdClass` are [`Value::Ext`]: they encode as an
//! object of their [`Extension::to_array`] (what `json_encode` does for an
//! `ArrayObject`, such as `Utopia\Database\Document`). Not modelled:
//! `JsonSerializable`, enums, recursion (a [`Value`] cannot contain itself)
//! and the engine's stack-size limit when encoding values nested thousands
//! of levels deep.

use std::fmt;
use std::ops::{BitAnd, BitOr, BitOrAssign};

use serde_json::{Map, Number, Value as Json};

use crate::number;
use crate::types::{Array, ArrayKey, Extension, KeyRef, Str, Value, numeric_key};
use crate::value;

/// `JSON_*` option bits for `json_encode`, `json_decode` and `json_validate`.
///
/// PHP passes options as `int`; [`Flags::from_php`] keeps the low 32 bits
/// like the engine's `(int)` cast. Unknown bits are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Flags(u32);

impl Flags {
    /// No options.
    pub const NONE: Flags = Flags(0);
    /// `JSON_OBJECT_AS_ARRAY` (decode): objects become arrays.
    pub const OBJECT_AS_ARRAY: Flags = Flags(1 << 0);
    /// `JSON_BIGINT_AS_STRING` (decode): integers beyond `i64` stay strings.
    pub const BIGINT_AS_STRING: Flags = Flags(1 << 1);
    /// `JSON_HEX_TAG`: `<` and `>` as `<`, `>`.
    pub const HEX_TAG: Flags = Flags(1 << 0);
    /// `JSON_HEX_AMP`: `&` as `&`.
    pub const HEX_AMP: Flags = Flags(1 << 1);
    /// `JSON_HEX_APOS`: `'` as `'`.
    pub const HEX_APOS: Flags = Flags(1 << 2);
    /// `JSON_HEX_QUOT`: `"` as `"`.
    pub const HEX_QUOT: Flags = Flags(1 << 3);
    /// `JSON_FORCE_OBJECT`: lists as objects.
    pub const FORCE_OBJECT: Flags = Flags(1 << 4);
    /// `JSON_NUMERIC_CHECK`: numeric strings as numbers.
    pub const NUMERIC_CHECK: Flags = Flags(1 << 5);
    /// `JSON_UNESCAPED_SLASHES`: `/` stays `/`.
    pub const UNESCAPED_SLASHES: Flags = Flags(1 << 6);
    /// `JSON_PRETTY_PRINT`: newlines and four-space indentation.
    pub const PRETTY_PRINT: Flags = Flags(1 << 7);
    /// `JSON_UNESCAPED_UNICODE`: non-ASCII characters stay raw (except U+2028/U+2029).
    pub const UNESCAPED_UNICODE: Flags = Flags(1 << 8);
    /// `JSON_PARTIAL_OUTPUT_ON_ERROR`: replace what cannot be encoded and keep going.
    pub const PARTIAL_OUTPUT_ON_ERROR: Flags = Flags(1 << 9);
    /// `JSON_PRESERVE_ZERO_FRACTION`: `1.0` stays `1.0`.
    pub const PRESERVE_ZERO_FRACTION: Flags = Flags(1 << 10);
    /// `JSON_UNESCAPED_LINE_TERMINATORS`: with `UNESCAPED_UNICODE`, U+2028/U+2029 stay raw.
    pub const UNESCAPED_LINE_TERMINATORS: Flags = Flags(1 << 11);
    /// `JSON_INVALID_UTF8_IGNORE`: drop invalid UTF-8.
    pub const INVALID_UTF8_IGNORE: Flags = Flags(1 << 20);
    /// `JSON_INVALID_UTF8_SUBSTITUTE`: replace invalid UTF-8 with U+FFFD.
    pub const INVALID_UTF8_SUBSTITUTE: Flags = Flags(1 << 21);
    /// `JSON_THROW_ON_ERROR`: PHP throws `JsonException` instead of setting the last error.
    pub const THROW_ON_ERROR: Flags = Flags(1 << 22);

    /// Options as PHP code passes them (an `int`, cast like the engine's `(int)`).
    pub const fn from_php(options: i64) -> Flags {
        Flags(options as u32)
    }

    /// The option bits, as PHP's `int`.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Whether every bit of `other` is set.
    pub const fn contains(self, other: Flags) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether any bit of `other` is set.
    pub const fn intersects(self, other: Flags) -> bool {
        self.0 & other.0 != 0
    }

    const fn without(self, other: Flags) -> Flags {
        Flags(self.0 & !other.0)
    }
}

impl BitOr for Flags {
    type Output = Flags;

    /// Combines two option sets.
    fn bitor(self, rhs: Flags) -> Flags {
        Flags(self.0 | rhs.0)
    }
}

impl BitOrAssign for Flags {
    /// Adds the options of `rhs`.
    fn bitor_assign(&mut self, rhs: Flags) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for Flags {
    type Output = Flags;

    /// Keeps the options set in both.
    fn bitand(self, rhs: Flags) -> Flags {
        Flags(self.0 & rhs.0)
    }
}

/// `JSON_ERROR_*`: what `json_last_error()` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// `JSON_ERROR_NONE`: no error.
    None = 0,
    /// `JSON_ERROR_DEPTH`: the maximum nesting depth was exceeded.
    Depth = 1,
    /// `JSON_ERROR_STATE_MISMATCH`: mismatched brackets or invalid JSON.
    StateMismatch = 2,
    /// `JSON_ERROR_CTRL_CHAR`: an unescaped control character in a string.
    CtrlChar = 3,
    /// `JSON_ERROR_SYNTAX`: invalid JSON syntax.
    Syntax = 4,
    /// `JSON_ERROR_UTF8`: malformed UTF-8.
    Utf8 = 5,
    /// `JSON_ERROR_RECURSION`: a value contains itself.
    Recursion = 6,
    /// `JSON_ERROR_INF_OR_NAN`: `INF` or `NAN` cannot be encoded.
    InfOrNan = 7,
    /// `JSON_ERROR_UNSUPPORTED_TYPE`: a value of a type JSON cannot hold.
    UnsupportedType = 8,
    /// `JSON_ERROR_INVALID_PROPERTY_NAME`: an object key starting with a NUL byte.
    InvalidPropertyName = 9,
    /// `JSON_ERROR_UTF16`: an unpaired UTF-16 surrogate in a `\u` escape.
    Utf16 = 10,
    /// `JSON_ERROR_NON_BACKED_ENUM`: a non-backed enum cannot be encoded.
    NonBackedEnum = 11,
}

impl ErrorCode {
    /// `json_last_error()`.
    pub fn code(self) -> i64 {
        self as i64
    }

    /// `json_last_error_msg()`.
    pub fn message(self) -> &'static str {
        match self {
            ErrorCode::None => "No error",
            ErrorCode::Depth => "Maximum stack depth exceeded",
            ErrorCode::StateMismatch => "State mismatch (invalid or malformed JSON)",
            ErrorCode::CtrlChar => "Control character error, possibly incorrectly encoded",
            ErrorCode::Syntax => "Syntax error",
            ErrorCode::Utf8 => "Malformed UTF-8 characters, possibly incorrectly encoded",
            ErrorCode::Recursion => "Recursion detected",
            ErrorCode::InfOrNan => "Inf and NaN cannot be JSON encoded",
            ErrorCode::UnsupportedType => "Type is not supported",
            ErrorCode::InvalidPropertyName => "The decoded property name is invalid",
            ErrorCode::Utf16 => "Single unpaired UTF-16 surrogate in unicode escape",
            ErrorCode::NonBackedEnum => "Non-backed enums have no default serialization",
        }
    }
}

/// Why a JSON function failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// The value could not be encoded or the input decoded. Without
    /// `JSON_THROW_ON_ERROR` PHP returns `false`/`null` and
    /// `json_last_error()` is this code; with it PHP throws `JsonException`
    /// (message [`ErrorCode::message`], code [`ErrorCode::code`]).
    Json(ErrorCode),
    /// `json_encode` with `JSON_PARTIAL_OUTPUT_ON_ERROR` after an error: PHP
    /// returns `json` (with `null`, `0` or `""` where values failed) and sets
    /// `json_last_error()` to `code`. It never throws, even with
    /// `JSON_THROW_ON_ERROR`.
    Partial {
        /// The partial output PHP returns.
        json: String,
        /// The error `json_last_error()` reports.
        code: ErrorCode,
    },
    /// An invalid argument: PHP throws `ValueError` with this message.
    Value(String),
    /// [`decode_value`] only: PHP decoded a number `serde_json::Value`
    /// cannot hold (`1e999` is `INF` in PHP). Use [`decode`] for those.
    Unrepresentable,
}

impl Error {
    /// The PHP exception class this error corresponds to.
    pub fn php_class(&self) -> &'static str {
        match self {
            Error::Json(_) | Error::Partial { .. } => "JsonException",
            Error::Value(_) => "ValueError",
            Error::Unrepresentable => "JsonException",
        }
    }

    /// `json_last_error()` after the call that failed (`0` for a `ValueError`,
    /// which PHP throws after resetting the last error).
    pub fn code(&self) -> ErrorCode {
        match self {
            Error::Json(code) | Error::Partial { code, .. } => *code,
            Error::Value(_) | Error::Unrepresentable => ErrorCode::None,
        }
    }

    /// The exception message.
    pub fn message(&self) -> &str {
        match self {
            Error::Json(code) | Error::Partial { code, .. } => code.message(),
            Error::Value(message) => message,
            Error::Unrepresentable => "The decoded value cannot be represented as serde_json::Value",
        }
    }
}

impl fmt::Display for Error {
    /// Writes the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}

/// `PHP_JSON_PARSER_DEFAULT_DEPTH`: the default `$depth` of every function.
pub const DEFAULT_DEPTH: i64 = 512;

// ---------------------------------------------------------------------------
// Encoding (ext/json/json_encoder.c)
// ---------------------------------------------------------------------------

/// `json_encode($value, $flags, $depth)`.
///
/// Returns the JSON text, or the error PHP reports: `Err(Error::Json)` where
/// PHP returns `false` (or throws with `JSON_THROW_ON_ERROR`), and
/// `Err(Error::Partial)` carrying the output PHP returns when
/// `JSON_PARTIAL_OUTPUT_ON_ERROR` is set. `depth` is cast to a C `int` like
/// PHP does; it is not validated (a depth below 1 fails on any array).
pub fn encode<X: Extension>(value: &Value<X>, flags: Flags, depth: i64) -> Result<String, Error> {
    let mut encoder =
        Encoder { out: Vec::with_capacity(512), depth: 0, max_depth: depth as i32, error: ErrorCode::None };
    // The engine ignores the encoder's return value here: the error code decides.
    let _ = encoder.value(value, flags);
    let json = String::from_utf8(encoder.out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    match encoder.error {
        ErrorCode::None => Ok(json),
        code if flags.contains(Flags::PARTIAL_OUTPUT_ON_ERROR) => Err(Error::Partial { json, code }),
        code => Err(Error::Json(code)),
    }
}

/// [`encode`] of `value` appended to `out`, as if it sat inside `nesting` arrays or objects
/// that the caller writes itself: the depth limit counts those levels too, so the bytes and
/// the failure are those [`encode`] gives for `value` at that place in the whole. On failure
/// `out` keeps what was written, and the error is [`Error::Json`] whatever the flags.
pub fn encode_into<X: Extension>(
    out: &mut Vec<u8>,
    value: &Value<X>,
    flags: Flags,
    depth: i64,
    nesting: i32,
) -> Result<(), Error> {
    let mut encoder =
        Encoder { out: std::mem::take(out), depth: nesting, max_depth: depth as i32, error: ErrorCode::None };
    let _ = encoder.value(value, flags);
    *out = encoder.out;
    match encoder.error {
        ErrorCode::None => Ok(()),
        code => Err(Error::Json(code)),
    }
}

struct Encoder {
    out: Vec<u8>,
    depth: i32,
    max_depth: i32,
    error: ErrorCode,
}

/// The engine's `FAILURE` while encoding: the error code is in the encoder.
struct Failed;

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Appends `s` as `json_encode()` writes a string without options, and says whether it
/// could: PHP refuses one that is not UTF-8, and what is appended then is not JSON.
pub fn push_string(out: &mut Vec<u8>, s: &[u8]) -> bool {
    push_string_with_flags(out, s, Flags::NONE)
}

/// Append one JSON string with the given escaping options. On failure the
/// caller must discard any partial output, as for [`push_string`].
pub fn push_string_with_flags(out: &mut Vec<u8>, s: &[u8], flags: Flags) -> bool {
    let mut encoder = Encoder { out: std::mem::take(out), depth: 0, max_depth: 0, error: ErrorCode::None };
    let written = encoder.string(s, flags).is_ok();
    *out = encoder.out;
    written
}

/// Appends the decimal digits of `i` (no allocation).
pub fn push_int(out: &mut Vec<u8>, i: i64) {
    let mut buf = [0u8; 20];
    let mut pos = buf.len();
    let mut n = i.unsigned_abs();
    loop {
        pos -= 1;
        buf[pos] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if i < 0 {
        out.push(b'-');
    }
    out.extend_from_slice(&buf[pos..]);
}

/// `json_encode($value, $flags)` of a value serde serializes (a struct, a
/// `serde_json::Value`), its strings and floats written as [`encode`] writes
/// them. serde decides the layout, so `JSON_PRETTY_PRINT`,
/// `JSON_FORCE_OBJECT` and `JSON_NUMERIC_CHECK` do not apply, and writes
/// `null` for a float that is not finite, where PHP fails.
pub fn to_vec<T: serde::Serialize + ?Sized>(value: &T, flags: Flags) -> Result<Vec<u8>, serde_json::Error> {
    let mut out = Vec::with_capacity(512);
    let formatter = Serde {
        flags: flags.without(Flags::NUMERIC_CHECK),
        encoder: Encoder { out: Vec::new(), depth: 0, max_depth: 0, error: ErrorCode::None },
    };
    value.serialize(&mut serde_json::Serializer::with_formatter(&mut out, formatter))?;
    Ok(out)
}

/// [`to_vec`] as text.
pub fn to_string<T: serde::Serialize + ?Sized>(value: &T, flags: Flags) -> Result<String, serde_json::Error> {
    let json = to_vec(value, flags)?;
    Ok(String::from_utf8(json).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// The serde formatter of [`to_vec`]: strings and floats through [`Encoder`].
struct Serde {
    flags: Flags,
    encoder: Encoder,
}

impl Serde {
    /// Writes `s` escaped as [`Encoder::string`] does, without its quotes.
    fn escaped<W: ?Sized + std::io::Write>(&mut self, writer: &mut W, s: &[u8]) -> std::io::Result<()> {
        self.encoder.out.clear();
        // Text from a `&str` is UTF-8, which PHP always encodes.
        let _ = self.encoder.string(s, self.flags);
        let quoted = &self.encoder.out;
        writer.write_all(&quoted[1..quoted.len() - 1])
    }
}

impl serde_json::ser::Formatter for Serde {
    fn write_string_fragment<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> std::io::Result<()> {
        self.escaped(writer, fragment.as_bytes())
    }

    fn write_char_escape<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        escape: serde_json::ser::CharEscape,
    ) -> std::io::Result<()> {
        use serde_json::ser::CharEscape;
        let byte = match escape {
            CharEscape::Quote => b'"',
            CharEscape::ReverseSolidus => b'\\',
            CharEscape::Solidus => b'/',
            CharEscape::Backspace => 0x08,
            CharEscape::FormFeed => 0x0c,
            CharEscape::LineFeed => b'\n',
            CharEscape::CarriageReturn => b'\r',
            CharEscape::Tab => b'\t',
            CharEscape::AsciiControl(byte) => byte,
        };
        self.escaped(writer, &[byte])
    }

    fn write_f64<W: ?Sized + std::io::Write>(&mut self, writer: &mut W, value: f64) -> std::io::Result<()> {
        self.encoder.out.clear();
        self.encoder.double(value, self.flags);
        writer.write_all(&self.encoder.out)
    }

    /// PHP has no `f32`: its shortest decimal, as a PHP float.
    fn write_f32<W: ?Sized + std::io::Write>(&mut self, writer: &mut W, value: f32) -> std::io::Result<()> {
        let value = value.to_string().parse().unwrap_or(f64::from(value));
        self.write_f64(writer, value)
    }
}

/// Appends the bytes of `s` from `pos` that `php_json_escape_string` copies
/// verbatim, eight at a time, and returns where the first byte it does not
/// copy is (or the end). `<`, `>`, `&` and `'` stop the copy only when `hex`
/// (some `JSON_HEX_*` option is set).
#[inline]
fn verbatim(out: &mut Vec<u8>, s: &[u8], mut pos: usize, hex: bool) -> usize {
    let stops = |w: u64| {
        let mut stop = bytes_ctrl_or_high(w) | bytes_eq(w, b'"') | bytes_eq(w, b'\\') | bytes_eq(w, b'/');
        if hex {
            stop |= bytes_eq(w, b'<') | bytes_eq(w, b'>') | bytes_eq(w, b'&') | bytes_eq(w, b'\'');
        }
        stop
    };
    while let Some(w) = word(s, pos) {
        let stop = stops(w);
        // The whole word (a fixed-size copy), then only its plain bytes kept.
        out.extend_from_slice(&w.to_le_bytes());
        if stop != 0 {
            let plain = (stop.trailing_zeros() / 8) as usize;
            out.truncate(out.len() - (8 - plain));
            return pos + plain;
        }
        pos += 8;
    }
    // The last bytes, padded to a word with a plain byte.
    let rest = s.len() - pos;
    if rest == 0 {
        return pos;
    }
    let w = match s.len().checked_sub(8).and_then(|last| word(s, last)) {
        Some(last) => last >> (8 * (8 - rest)),
        None => s[pos..].iter().rev().fold(0, |w, &b| w << 8 | u64::from(b)),
    } | (ONES * u64::from(b'a')) << (8 * rest);
    let plain = ((stops(w).trailing_zeros() / 8) as usize).min(rest);
    out.extend_from_slice(&w.to_le_bytes());
    out.truncate(out.len() - (8 - plain));
    pos + plain
}

impl Encoder {
    fn pretty_char(&mut self, flags: Flags, c: u8) {
        if flags.contains(Flags::PRETTY_PRINT) {
            self.out.push(c);
        }
    }

    fn pretty_indent(&mut self, flags: Flags) {
        if flags.contains(Flags::PRETTY_PRINT) {
            for _ in 0..self.depth {
                self.out.extend_from_slice(b"    ");
            }
        }
    }

    /// `php_json_encode_zval`.
    fn value<X: Extension>(&mut self, value: &Value<X>, flags: Flags) -> Result<(), Failed> {
        match value {
            Value::Null => self.out.extend_from_slice(b"null"),
            Value::Bool(true) => self.out.extend_from_slice(b"true"),
            Value::Bool(false) => self.out.extend_from_slice(b"false"),
            Value::Int(i) => push_int(&mut self.out, *i),
            Value::Float(f) => {
                if f.is_finite() {
                    self.double(*f, flags);
                } else {
                    self.error = ErrorCode::InfOrNan;
                    self.out.push(b'0');
                }
            }
            Value::Str(s) => return self.string(s, flags),
            Value::Array(a) => {
                let as_object = flags.contains(Flags::FORCE_OBJECT) || !a.is_list();
                return self.container(a, as_object, false, flags);
            }
            Value::Object(a) => return self.container(a, true, true, flags),
            Value::Ext(x) => return self.container(&x.to_array(), true, true, flags),
        }
        Ok(())
    }

    /// `php_json_encode_double`.
    fn double(&mut self, d: f64, flags: Flags) {
        let start = self.out.len();
        number::serialize_into(&mut self.out, d);
        if flags.contains(Flags::PRESERVE_ZERO_FRACTION) && !self.out[start..].contains(&b'.') {
            self.out.extend_from_slice(b".0");
        }
    }

    /// `php_json_encode_array` for arrays and `stdClass` objects.
    fn container<X: Extension>(
        &mut self,
        entries: &Array<X>,
        as_object: bool,
        is_object: bool,
        flags: Flags,
    ) -> Result<(), Failed> {
        let mut need_comma = false;
        self.out.push(if as_object { b'{' } else { b'[' });
        self.depth += 1;
        for (key, data) in entries.iter() {
            if !as_object {
                if need_comma {
                    self.out.push(b',');
                } else {
                    need_comma = true;
                }
                self.pretty_char(flags, b'\n');
                self.pretty_indent(flags);
            } else {
                match key {
                    KeyRef::Str(k) => {
                        if is_object && k.first() == Some(&0) {
                            // Skip protected and private members.
                            continue;
                        }
                        if need_comma {
                            self.out.push(b',');
                        } else {
                            need_comma = true;
                        }
                        self.pretty_char(flags, b'\n');
                        self.pretty_indent(flags);
                        if self.string(k, flags.without(Flags::NUMERIC_CHECK)).is_err()
                            && flags.contains(Flags::PARTIAL_OUTPUT_ON_ERROR)
                        {
                            self.out.truncate(self.out.len() - 4);
                            self.out.extend_from_slice(b"\"\"");
                        }
                    }
                    KeyRef::Int(index) => {
                        if need_comma {
                            self.out.push(b',');
                        } else {
                            need_comma = true;
                        }
                        self.pretty_char(flags, b'\n');
                        self.pretty_indent(flags);
                        self.out.push(b'"');
                        push_int(&mut self.out, index);
                        self.out.push(b'"');
                    }
                }
                self.out.push(b':');
                self.pretty_char(flags, b' ');
            }
            if self.value(data, flags).is_err() && !flags.contains(Flags::PARTIAL_OUTPUT_ON_ERROR) {
                return Err(Failed);
            }
        }
        if self.depth > self.max_depth {
            self.error = ErrorCode::Depth;
            if !flags.contains(Flags::PARTIAL_OUTPUT_ON_ERROR) {
                return Err(Failed);
            }
        }
        self.depth -= 1;
        // Only keep the closing bracket on the same line for empty arrays/objects.
        if need_comma {
            self.pretty_char(flags, b'\n');
            self.pretty_indent(flags);
        }
        self.out.push(if as_object { b'}' } else { b']' });
        Ok(())
    }

    /// `php_json_escape_string`. Inlined up to the first byte that is not
    /// copied as it is; [`Encoder::escape`] goes on from there.
    #[inline]
    fn string(&mut self, s: &[u8], flags: Flags) -> Result<(), Failed> {
        if s.is_empty() {
            self.out.extend_from_slice(b"\"\"");
            return Ok(());
        }
        if flags.contains(Flags::NUMERIC_CHECK) && self.numeric(s, flags) {
            return Ok(());
        }
        let checkpoint = self.out.len();
        self.out.reserve(s.len() + 2);
        self.out.push(b'"');
        let hex = flags.intersects(Flags::HEX_TAG | Flags::HEX_AMP | Flags::HEX_APOS);
        let pos = verbatim(&mut self.out, s, 0, hex);
        if pos == s.len() {
            self.out.push(b'"');
            return Ok(());
        }
        self.escape(s, pos, checkpoint, flags)
    }

    /// `JSON_NUMERIC_CHECK`: writes `s` as a number when it is a numeric
    /// string PHP encodes as one, and says whether it did.
    #[inline(never)]
    fn numeric(&mut self, s: &[u8], flags: Flags) -> bool {
        match std::str::from_utf8(s).ok().and_then(value::numeric_str) {
            Some(value::Number::Int(i)) => push_int(&mut self.out, i),
            Some(value::Number::Float(d)) if d.is_finite() => self.double(d, flags),
            _ => return false,
        }
        true
    }

    /// The rest of [`Encoder::string`] from `pos`, a byte to escape (or to
    /// check, from 0x80), after the opening quote at `checkpoint`.
    #[inline(never)]
    fn escape(&mut self, s: &[u8], mut pos: usize, checkpoint: usize, flags: Flags) -> Result<(), Failed> {
        let hex = flags.intersects(Flags::HEX_TAG | Flags::HEX_AMP | Flags::HEX_APOS);
        loop {
            let us = s[pos];
            if us >= 0x80 {
                match next_utf8_char(&s[pos..]) {
                    Err(advance) => {
                        if flags.contains(Flags::INVALID_UTF8_IGNORE) {
                            // Ignore the invalid sequence.
                        } else if flags.contains(Flags::INVALID_UTF8_SUBSTITUTE) {
                            if flags.contains(Flags::UNESCAPED_UNICODE) {
                                self.out.extend_from_slice("\u{fffd}".as_bytes());
                            } else {
                                self.out.extend_from_slice(b"\\ufffd");
                            }
                        } else {
                            self.out.truncate(checkpoint);
                            self.error = ErrorCode::Utf8;
                            if flags.contains(Flags::PARTIAL_OUTPUT_ON_ERROR) {
                                self.out.extend_from_slice(b"null");
                            }
                            return Err(Failed);
                        }
                        pos += advance;
                    }
                    Ok((c, len)) => {
                        if flags.contains(Flags::UNESCAPED_UNICODE)
                            && (flags.contains(Flags::UNESCAPED_LINE_TERMINATORS) || !(0x2028..=0x2029).contains(&c))
                        {
                            self.out.extend_from_slice(&s[pos..pos + len]);
                        } else if c >= 0x10000 {
                            let c = c - 0x10000;
                            self.unicode_escape(0xd800 | (c >> 10));
                            self.unicode_escape(0xdc00 | (c & 0x3ff));
                        } else {
                            self.unicode_escape(c);
                        }
                        pos += len;
                    }
                }
            } else {
                pos += 1;
                // Each escape a fixed-size copy (a slice chosen at run time
                // would be a `memcpy` call).
                match us {
                    b'"' if flags.contains(Flags::HEX_QUOT) => self.out.extend_from_slice(b"\\u0022"),
                    b'"' => self.out.extend_from_slice(b"\\\""),
                    b'\\' => self.out.extend_from_slice(b"\\\\"),
                    b'/' if flags.contains(Flags::UNESCAPED_SLASHES) => self.out.push(b'/'),
                    b'/' => self.out.extend_from_slice(b"\\/"),
                    0x08 => self.out.extend_from_slice(b"\\b"),
                    0x0c => self.out.extend_from_slice(b"\\f"),
                    b'\n' => self.out.extend_from_slice(b"\\n"),
                    b'\r' => self.out.extend_from_slice(b"\\r"),
                    b'\t' => self.out.extend_from_slice(b"\\t"),
                    b'<' if flags.contains(Flags::HEX_TAG) => self.out.extend_from_slice(b"\\u003C"),
                    b'>' if flags.contains(Flags::HEX_TAG) => self.out.extend_from_slice(b"\\u003E"),
                    b'&' if flags.contains(Flags::HEX_AMP) => self.out.extend_from_slice(b"\\u0026"),
                    b'\'' if flags.contains(Flags::HEX_APOS) => self.out.extend_from_slice(b"\\u0027"),
                    b'<' | b'>' | b'&' | b'\'' => self.out.push(us),
                    c => self.unicode_escape(u32::from(c)),
                }
            }
            pos = verbatim(&mut self.out, s, pos, hex);
            if pos == s.len() {
                break;
            }
        }
        self.out.push(b'"');
        Ok(())
    }

    fn unicode_escape(&mut self, us: u32) {
        self.out.extend_from_slice(&[
            b'\\',
            b'u',
            HEX[((us >> 12) & 0xf) as usize],
            HEX[((us >> 8) & 0xf) as usize],
            HEX[((us >> 4) & 0xf) as usize],
            HEX[(us & 0xf) as usize],
        ]);
    }
}

/// `php_next_utf8_char`: the code point at the start of `s` and its length,
/// or the number of bytes PHP skips as one invalid sequence (UTR #36
/// strategy 2: an invalid sequence never swallows a byte that could start a
/// valid one).
pub fn next_utf8_char(s: &[u8]) -> Result<(u32, usize), usize> {
    let lead = |c: u8| c < 0x80 || (0xc2..=0xf4).contains(&c);
    let trail = |c: u8| (0x80..=0xbf).contains(&c);
    let avail = s.len();
    let c = *s.first().ok_or(1usize)?;
    if c < 0x80 {
        Ok((u32::from(c), 1))
    } else if c < 0xc2 {
        Err(1)
    } else if c < 0xe0 {
        if avail < 2 {
            return Err(1);
        }
        if !trail(s[1]) {
            return Err(if lead(s[1]) { 1 } else { 2 });
        }
        Ok(((u32::from(c) & 0x1f) << 6 | (u32::from(s[1]) & 0x3f), 2))
    } else if c < 0xf0 {
        if avail < 3 || !trail(s[1]) || !trail(s[2]) {
            return Err(if avail < 2 || lead(s[1]) {
                1
            } else if avail < 3 || lead(s[2]) {
                2
            } else {
                3
            });
        }
        let ch = (u32::from(c) & 0x0f) << 12 | (u32::from(s[1]) & 0x3f) << 6 | (u32::from(s[2]) & 0x3f);
        if ch < 0x800 || (0xd800..=0xdfff).contains(&ch) {
            return Err(3);
        }
        Ok((ch, 3))
    } else if c < 0xf5 {
        if avail < 4 || !trail(s[1]) || !trail(s[2]) || !trail(s[3]) {
            return Err(if avail < 2 || lead(s[1]) {
                1
            } else if avail < 3 || lead(s[2]) {
                2
            } else if avail < 4 || lead(s[3]) {
                3
            } else {
                4
            });
        }
        let ch = (u32::from(c) & 0x07) << 18
            | (u32::from(s[1]) & 0x3f) << 12
            | (u32::from(s[2]) & 0x3f) << 6
            | (u32::from(s[3]) & 0x3f);
        if !(0x10000..=0x10ffff).contains(&ch) {
            return Err(4);
        }
        Ok((ch, 4))
    } else {
        Err(1)
    }
}

// ---------------------------------------------------------------------------
// Decoding (ext/json/json_scanner.re, ext/json/json_parser.y)
// ---------------------------------------------------------------------------

/// `json_decode($json, $assoc, $depth, $flags)`.
///
/// `assoc` overrides `JSON_OBJECT_AS_ARRAY` in `flags` when it is not
/// `None`, as in PHP. Objects decode to [`Value::Object`] (`stdClass`) or, in
/// array mode, to [`Value::Array`] with PHP's key rules (`"7"` is key `7`).
/// Errors: [`Error::Json`] with PHP's code (empty input is a syntax error),
/// [`Error::Value`] when `depth` is not in `1..=i32::MAX`.
pub fn decode(json: &[u8], assoc: Option<bool>, depth: i64, flags: Flags) -> Result<Value, Error> {
    decode_ext(json, assoc, depth, flags)
}

/// [`decode`] into a [`Value`] of any extension `X` (a decoded value never
/// holds one), so a library with its own object type decodes without a copy.
pub fn decode_ext<X: Extension>(json: &[u8], assoc: Option<bool>, depth: i64, flags: Flags) -> Result<Value<X>, Error> {
    let mut flags = flags;
    match assoc {
        Some(true) => flags |= Flags::OBJECT_AS_ARRAY,
        Some(false) => flags = flags.without(Flags::OBJECT_AS_ARRAY),
        None => {}
    }
    let depth = decode_depth(json, depth, "json_decode(): Argument #3 ($depth)")?;
    let builder = PhpBuilder::<X> { assoc: flags.contains(Flags::OBJECT_AS_ARRAY), ext: std::marker::PhantomData };
    parse(json, flags, depth, &builder).map_err(ParseError::into_error)
}

/// `json_decode($json, true, $depth, $flags)` into the request model
/// (`serde_json::Value`): PHP arrays that are lists become JSON arrays (so
/// `{"0":"a"}` decodes to `["a"]`, as PHP's `[0 => 'a']` is a list), other
/// arrays objects; empty objects become `[]`.
///
/// Fails with [`Error::Unrepresentable`] where PHP decodes a number to an
/// infinite float (`1e999`), which `serde_json::Value` cannot hold.
pub fn decode_value(json: &[u8], depth: i64, flags: Flags) -> Result<Json, Error> {
    let depth = decode_depth(json, depth, "json_decode(): Argument #3 ($depth)")?;
    parse(json, flags | Flags::OBJECT_AS_ARRAY, depth, &ValueBuilder).map_err(ParseError::into_error)
}

/// `json_validate($json, $depth, $flags)`: `Ok(())` when PHP returns `true`.
///
/// Only `JSON_INVALID_UTF8_IGNORE` is accepted in `flags` (PHP throws
/// `ValueError` for anything else). Property names starting with NUL are
/// valid here (they only fail when decoding to `stdClass`).
pub fn validate(json: &[u8], depth: i64, flags: Flags) -> Result<(), Error> {
    if flags != Flags::NONE && flags != Flags::INVALID_UTF8_IGNORE {
        return Err(Error::Value(
            "json_validate(): Argument #3 ($flags) must be a valid flag (allowed flags: JSON_INVALID_UTF8_IGNORE)"
                .into(),
        ));
    }
    let depth = decode_depth(json, depth, "json_validate(): Argument #2 ($depth)")?;
    parse(json, flags, depth, &Validator).map_err(ParseError::into_error)
}

/// The argument checks `json_decode` and `json_validate` make before parsing.
fn decode_depth(json: &[u8], depth: i64, argument: &str) -> Result<i32, Error> {
    if json.is_empty() {
        return Err(Error::Json(ErrorCode::Syntax));
    }
    if depth <= 0 {
        return Err(Error::Value(format!("{argument} must be greater than 0")));
    }
    if depth > i64::from(i32::MAX) {
        return Err(Error::Value(format!("{argument} must be less than {}", i32::MAX)));
    }
    Ok(depth as i32)
}

/// The text of a string token: the input bytes when the string has no
/// escapes (valid UTF-8, as the scanner checked), or the decoded bytes (a
/// short string inline, a longer one in a buffer of its size).
enum Text<'a> {
    Raw(&'a [u8]),
    Short(Str),
    Decoded(Vec<u8>),
}

impl Text<'_> {
    /// The decoded bytes in `buf`, copied out.
    fn decoded(buf: &[u8]) -> Self {
        if buf.len() <= Str::INLINE { Text::Short(Str::copy_from(buf)) } else { Text::Decoded(buf.to_vec()) }
    }

    fn as_bytes(&self) -> &[u8] {
        match self {
            Text::Raw(b) => b,
            Text::Short(s) => s,
            Text::Decoded(v) => v,
        }
    }

    /// The text as a PHP string (no copy of decoded bytes).
    #[inline(always)]
    fn into_str(self) -> Str {
        match self {
            Text::Raw(b) => Str::copy_from(b),
            Text::Short(s) => s,
            Text::Decoded(v) => Str::from(v),
        }
    }

    /// The text as a Rust string (the scanner only produces UTF-8).
    fn into_string(self) -> String {
        match self {
            Text::Raw(b) => String::from_utf8_lossy(b).into_owned(),
            Text::Short(s) => String::from_utf8_lossy(&s).into_owned(),
            Text::Decoded(v) => {
                String::from_utf8(v).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
            }
        }
    }
}

/// A token of PHP's JSON scanner. A number's or a string's value stays in
/// the [`Scanner`] until it is taken, so a token fits in a register.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    Comma,
    Null,
    True,
    False,
    /// [`Scanner::int`].
    Int,
    /// [`Scanner::double`].
    Double,
    /// [`Scanner::text`]: a string (also a big integer with `JSON_BIGINT_AS_STRING`).
    Str,
    /// The end of the input.
    End,
}

/// The value of a scalar token, as the builders take it.
enum Scalar<'a> {
    Null,
    True,
    False,
    Int(i64),
    Double(f64),
    Str(Text<'a>),
}

struct Scanner<'a> {
    s: &'a [u8],
    pos: usize,
    flags: Flags,
    /// Whether string tokens need their text (not when only validating).
    keep: bool,
    /// Where strings with escapes are decoded (reused for each).
    buf: Vec<u8>,
    /// The value of the last [`Token::Int`].
    int: i64,
    /// The value of the last [`Token::Double`].
    double: f64,
    /// The text of the last [`Token::Str`].
    text: Text<'a>,
}

/// Length of the valid UTF-8 sequence (scanner byte ranges) at the start of
/// `s`, if one starts there.
fn utf8_len(s: &[u8]) -> Option<usize> {
    let t = |i: usize| s.get(i).is_some_and(|b| (0x80..=0xbf).contains(b));
    let c = *s.first()?;
    match c {
        0x00..=0x7f => Some(1),
        0xc2..=0xdf if t(1) => Some(2),
        0xe0 if s.get(1).is_some_and(|b| (0xa0..=0xbf).contains(b)) && t(2) => Some(3),
        0xe1..=0xec | 0xee..=0xef if t(1) && t(2) => Some(3),
        0xed if s.get(1).is_some_and(|b| (0x80..=0x9f).contains(b)) && t(2) => Some(3),
        0xf0 if s.get(1).is_some_and(|b| (0x90..=0xbf).contains(b)) && t(2) && t(3) => Some(4),
        0xf1..=0xf3 if t(1) && t(2) && t(3) => Some(4),
        0xf4 if s.get(1).is_some_and(|b| (0x80..=0x8f).contains(b)) && t(2) && t(3) => Some(4),
        _ => None,
    }
}

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = 0x8080_8080_8080_8080;

/// The eight bytes of `s` at `pos`, little-endian, when there are eight.
#[inline(always)]
fn word(s: &[u8], pos: usize) -> Option<u64> {
    let chunk: [u8; 8] = s.get(pos..pos + 8)?.try_into().ok()?;
    Some(u64::from_le_bytes(chunk))
}

/// The high bit of each byte of `w` equal to `b`. Exact up to the first match:
/// a borrow can only mark bytes after a byte that matched.
#[inline(always)]
fn bytes_eq(w: u64, b: u8) -> u64 {
    let x = w ^ (ONES * u64::from(b));
    x.wrapping_sub(ONES) & !x & HIGH
}

/// The high bit of each byte of `w` below 0x20 or from 0x80 (exact up to the
/// first match, as in [`bytes_eq`]).
#[inline(always)]
fn bytes_ctrl_or_high(w: u64) -> u64 {
    (w | w.wrapping_sub(ONES * 0x20)) & HIGH
}

/// Where the first byte from `pos` that is not JSON whitespace (space, tab,
/// CR, LF) is.
#[inline(always)]
fn whitespace(s: &[u8], mut pos: usize) -> usize {
    while let Some(b' ' | b'\t' | b'\r' | b'\n') = s.get(pos) {
        pos += 1;
    }
    pos
}

/// Where the first special string byte from `pos` is (a quote, a backslash,
/// a control character, or a byte from 0x80), stepping eight bytes at a
/// time; within the last seven bytes of `s`, `pos` itself (the caller reads
/// those one by one).
#[inline]
fn plain(s: &[u8], mut pos: usize) -> usize {
    while let Some(w) = word(s, pos) {
        let special = bytes_ctrl_or_high(w) | bytes_eq(w, b'"') | bytes_eq(w, b'\\');
        if special != 0 {
            return pos + (special.trailing_zeros() / 8) as usize;
        }
        pos += 8;
    }
    pos
}

fn hex4(s: &[u8]) -> Option<u32> {
    if s.len() < 4 {
        return None;
    }
    let mut v = 0;
    for &b in &s[..4] {
        v = v << 4 | char::from(b).to_digit(16)?;
    }
    Some(v)
}

impl<'a> Scanner<'a> {
    /// `php_json_scan`: the next token, or the scanner's error.
    fn next(&mut self) -> Result<Token, ErrorCode> {
        let s = self.s;
        self.pos = whitespace(s, self.pos);
        let Some(&c) = s.get(self.pos) else {
            // The NUL terminator after the input.
            return Ok(Token::End);
        };
        let token = match c {
            b'{' => Token::LBrace,
            b'}' => Token::RBrace,
            b'[' => Token::LBracket,
            b']' => Token::RBracket,
            b':' => Token::Colon,
            b',' => Token::Comma,
            b'"' => {
                self.pos += 1;
                return self.string();
            }
            b'-' | b'0'..=b'9' => {
                if let Some(t) = self.number() {
                    return Ok(t);
                }
                return Err(ErrorCode::Syntax);
            }
            _ if s[self.pos..].starts_with(b"null") => {
                self.pos += 4;
                return Ok(Token::Null);
            }
            _ if s[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                return Ok(Token::True);
            }
            _ if s[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                return Ok(Token::False);
            }
            0x00..=0x1f => return Err(ErrorCode::CtrlChar),
            _ => {
                return Err(if utf8_len(&s[self.pos..]).is_some() { ErrorCode::Syntax } else { ErrorCode::Utf8 });
            }
        };
        self.pos += 1;
        Ok(token)
    }

    /// The text of the last [`Token::Str`], taken.
    #[inline]
    fn take_text(&mut self) -> Text<'a> {
        std::mem::replace(&mut self.text, Text::Raw(b""))
    }

    /// The value of a scalar token just read (`None` for other tokens).
    #[inline]
    fn scalar(&mut self, token: Token) -> Option<Scalar<'a>> {
        Some(match token {
            Token::Null => Scalar::Null,
            Token::True => Scalar::True,
            Token::False => Scalar::False,
            Token::Int => Scalar::Int(self.int),
            Token::Double => Scalar::Double(self.double),
            Token::Str => Scalar::Str(self.take_text()),
            _ => return None,
        })
    }

    /// `INT`, `FLOAT` or `EXP` at the cursor (longest match), or `None` when
    /// none matches (a lone `-`).
    fn number(&mut self) -> Option<Token> {
        let s = self.s;
        let start = self.pos;
        let mut i = start;
        let negative = s[i] == b'-';
        if negative {
            i += 1;
        }
        match s.get(i) {
            Some(b'0') => i += 1,
            Some(b'1'..=b'9') => {
                while s.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
            }
            _ => return None,
        }
        let int_end = i;
        let mut is_double = false;
        if s.get(i) == Some(&b'.') && s.get(i + 1).is_some_and(u8::is_ascii_digit) {
            i += 2;
            while s.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            is_double = true;
        }
        if matches!(s.get(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(s.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if s.get(j).is_some_and(u8::is_ascii_digit) {
                while s.get(j).is_some_and(u8::is_ascii_digit) {
                    j += 1;
                }
                i = j;
                is_double = true;
            }
        }
        self.pos = i;
        // The token is ASCII digits, signs, '.', 'e': valid UTF-8.
        let text = || std::str::from_utf8(&s[start..i]).unwrap_or("0");
        if is_double {
            self.double = text().parse().unwrap_or(0.0);
            return Some(Token::Double);
        }
        debug_assert_eq!(int_end, i);
        let digits = &s[start + usize::from(negative)..int_end];
        let bigint = digits.len() > 19
            || (digits.len() == 19
                && !(digits < &b"9223372036854775808"[..] || (digits == b"9223372036854775808" && negative)));
        if !bigint {
            // At most 19 digits within the range of `i64` (or its minimum).
            let magnitude = digits.iter().fold(0u64, |m, d| m * 10 + u64::from(d - b'0'));
            let i = if negative { 0u64.wrapping_sub(magnitude) as i64 } else { magnitude as i64 };
            self.int = i;
            return Some(Token::Int);
        }
        if self.flags.contains(Flags::BIGINT_AS_STRING) {
            self.text = Text::Raw(&s[start..i]);
            return Some(Token::Str);
        }
        self.double = text().parse().unwrap_or(0.0);
        Some(Token::Double)
    }

    /// A string after its opening quote (`STR_P1`, then `STR_P2`).
    fn string(&mut self) -> Result<Token, ErrorCode> {
        let s = self.s;
        let start = self.pos;
        // The common case: no escapes and valid UTF-8, borrowed from the input.
        loop {
            self.pos = plain(s, self.pos);
            let Some(&c) = s.get(self.pos) else {
                // The NUL terminator is a control character inside a string.
                return Err(ErrorCode::CtrlChar);
            };
            match c {
                0x00..=0x1f => return Err(ErrorCode::CtrlChar),
                b'"' => {
                    let raw = &s[start..self.pos];
                    self.pos += 1;
                    self.text = Text::Raw(raw);
                    return Ok(Token::Str);
                }
                b'\\' => break,
                0x20..=0x7f => self.pos += 1,
                _ => match utf8_len(&s[self.pos..]) {
                    Some(n) => self.pos += n,
                    None => break,
                },
            }
        }
        self.decode_string(start)
    }

    /// The rest of a string that has escapes or invalid UTF-8, decoded into
    /// the scanner's buffer, then copied out at its size.
    fn decode_string(&mut self, start: usize) -> Result<Token, ErrorCode> {
        let s = self.s;
        let substitute = self.flags.contains(Flags::INVALID_UTF8_SUBSTITUTE);
        let tolerant = self.flags.intersects(Flags::INVALID_UTF8_IGNORE | Flags::INVALID_UTF8_SUBSTITUTE);
        let keep = self.keep;
        let out = &mut self.buf;
        out.clear();
        if keep {
            out.extend_from_slice(&s[start..self.pos]);
        }
        let push_char = |out: &mut Vec<u8>, c: char| {
            if keep {
                out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        };
        let mut run = self.pos;
        loop {
            // Between escapes too (`\/` in every URL PHP encodes).
            self.pos = plain(s, self.pos);
            let Some(&c) = s.get(self.pos) else {
                // The NUL terminator is a control character inside a string.
                return Err(ErrorCode::CtrlChar);
            };
            match c {
                0x00..=0x1f => return Err(ErrorCode::CtrlChar),
                b'"' => {
                    self.pos += 1;
                    if keep {
                        out.extend_from_slice(&s[run..self.pos - 1]);
                        self.text = Text::decoded(out);
                    }
                    return Ok(Token::Str);
                }
                b'\\' => {
                    if keep {
                        out.extend_from_slice(&s[run..self.pos]);
                    }
                    let esc = s.get(self.pos + 1).copied();
                    let decoded = match esc {
                        Some(b'"') => b'"',
                        Some(b'\\') => b'\\',
                        Some(b'/') => b'/',
                        Some(b'b') => 0x08,
                        Some(b'f') => 0x0c,
                        Some(b'n') => b'\n',
                        Some(b'r') => b'\r',
                        Some(b't') => b'\t',
                        Some(b'u') => {
                            let Some(code) = hex4(&s[self.pos + 2..]) else {
                                return Err(ErrorCode::Syntax);
                            };
                            if (0xd800..=0xdbff).contains(&code)
                                && s.get(self.pos + 6) == Some(&b'\\')
                                && s.get(self.pos + 7) == Some(&b'u')
                                && let Some(low) = hex4(&s[self.pos + 8..]).filter(|l| (0xdc00..=0xdfff).contains(l))
                            {
                                let c = 0x10000 + ((code & 0x3ff) << 10) + (low & 0x3ff);
                                push_char(out, char::from_u32(c).unwrap_or('\u{fffd}'));
                                self.pos += 12;
                                run = self.pos;
                                continue;
                            }
                            match char::from_u32(code) {
                                Some(ch) => {
                                    push_char(out, ch);
                                    self.pos += 6;
                                    run = self.pos;
                                    continue;
                                }
                                None => return Err(ErrorCode::Utf16),
                            }
                        }
                        _ => return Err(ErrorCode::Syntax),
                    };
                    if keep {
                        out.push(decoded);
                    }
                    self.pos += 2;
                    run = self.pos;
                }
                0x20..=0x7f => self.pos += 1,
                _ => match utf8_len(&s[self.pos..]) {
                    Some(n) => self.pos += n,
                    None if tolerant => {
                        if keep {
                            out.extend_from_slice(&s[run..self.pos]);
                        }
                        if substitute {
                            push_char(out, '\u{fffd}');
                        }
                        self.pos += 1;
                        run = self.pos;
                    }
                    None => return Err(ErrorCode::Utf8),
                },
            }
        }
    }
}

/// How the parser builds values: `stdClass`/arrays as [`Value`], the request
/// model as `serde_json::Value`, or nothing (`json_validate`). Containers are
/// built once complete, from their entries, so they are allocated at their size.
trait Build {
    type Value;
    type Key;

    /// Whether strings are needed (their text is not decoded otherwise).
    fn text(&self) -> bool {
        true
    }
    /// The value of a scalar token.
    fn scalar(&self, token: Scalar<'_>) -> Result<Self::Value, ParseError>;
    /// The key of a member, when the member is complete (`php_json_parser_object_update`'s checks).
    fn key(&self, key: Text<'_>) -> Result<Self::Key, ParseError>;
    /// An array of these elements.
    fn array(&self, items: Vec<Self::Value>) -> Self::Value;
    /// An object of these members, assigned in order.
    fn object(&self, members: Vec<(Self::Key, Self::Value)>) -> Self::Value;
}

enum ParseError {
    Code(ErrorCode),
    Unrepresentable,
}

impl From<ErrorCode> for ParseError {
    /// The error `code`.
    fn from(code: ErrorCode) -> Self {
        ParseError::Code(code)
    }
}

impl ParseError {
    fn into_error(self) -> Error {
        match self {
            ParseError::Code(code) => Error::Json(code),
            ParseError::Unrepresentable => Error::Unrepresentable,
        }
    }
}

struct PhpBuilder<X> {
    assoc: bool,
    ext: std::marker::PhantomData<fn() -> X>,
}

impl<X: Extension> Build for PhpBuilder<X> {
    type Value = Value<X>;
    type Key = ArrayKey;

    /// The PHP value of a scalar token.
    #[inline(always)]
    fn scalar(&self, token: Scalar<'_>) -> Result<Value<X>, ParseError> {
        Ok(match token {
            Scalar::Null => Value::Null,
            Scalar::True => Value::Bool(true),
            Scalar::False => Value::Bool(false),
            Scalar::Int(i) => Value::Int(i),
            Scalar::Double(d) => Value::Float(d),
            Scalar::Str(s) => Value::Str(s.into_str()),
        })
    }

    /// A normalised key in assoc mode; a property name (not starting with NUL) otherwise.
    fn key(&self, key: Text<'_>) -> Result<ArrayKey, ParseError> {
        if self.assoc {
            // `zend_symtable_update`.
            return Ok(match numeric_key(key.as_bytes()) {
                Some(i) => ArrayKey::Int(i),
                None => ArrayKey::Str(key.into_str()),
            });
        }
        if key.as_bytes().first() == Some(&0) {
            return Err(ParseError::Code(ErrorCode::InvalidPropertyName));
        }
        Ok(ArrayKey::Str(key.into_str()))
    }

    /// The decoded list as a PHP array.
    fn array(&self, items: Vec<Value<X>>) -> Value<X> {
        if items.is_empty() {
            return Value::Array(Array::new());
        }
        Value::Array(Array::from_list(items))
    }

    /// The object as a PHP array (assoc mode) or a `stdClass`.
    fn object(&self, members: Vec<(ArrayKey, Value<X>)>) -> Value<X> {
        // Each member assigned in order, as `$a[$k] = $v`.
        let object = Array::from_pairs(members);
        if self.assoc { Value::Array(object) } else { Value::Object(object) }
    }
}

struct ValueBuilder;

impl Build for ValueBuilder {
    type Value = Json;
    type Key = String;

    /// The `serde_json::Value` of a scalar token (`Unrepresentable` for `INF`).
    fn scalar(&self, token: Scalar<'_>) -> Result<Json, ParseError> {
        Ok(match token {
            Scalar::Null => Json::Null,
            Scalar::True => Json::Bool(true),
            Scalar::False => Json::Bool(false),
            Scalar::Int(i) => Json::from(i),
            Scalar::Double(d) => Json::Number(Number::from_f64(d).ok_or(ParseError::Unrepresentable)?),
            Scalar::Str(s) => Json::String(s.into_string()),
        })
    }

    /// The member name.
    fn key(&self, key: Text<'_>) -> Result<String, ParseError> {
        Ok(key.into_string())
    }

    /// The JSON array.
    fn array(&self, items: Vec<Json>) -> Json {
        Json::Array(items)
    }

    /// The JSON object (a repeated key replaces the value in place, as
    /// `zend_symtable_update` does), or a JSON array when its keys are
    /// `0, 1, 2...` (as PHP's array would be a list).
    fn object(&self, members: Vec<(String, Json)>) -> Json {
        let mut object = Map::with_capacity(members.len());
        for (k, v) in members {
            object.insert(k, v);
        }
        let is_list = object.keys().enumerate().all(|(i, k)| numeric_key(k.as_bytes()) == Some(i as i64));
        if is_list { Json::Array(object.into_iter().map(|(_, v)| v).collect()) } else { Json::Object(object) }
    }
}

struct Validator;

impl Build for Validator {
    type Value = ();
    type Key = ();

    /// No: validating needs no text.
    fn text(&self) -> bool {
        false
    }

    /// Accepts any scalar.
    fn scalar(&self, _: Scalar<'_>) -> Result<(), ParseError> {
        Ok(())
    }

    /// Accepts any member name.
    fn key(&self, _: Text<'_>) -> Result<(), ParseError> {
        Ok(())
    }

    /// Builds nothing.
    fn array(&self, _: Vec<()>) {}

    /// Builds nothing.
    fn object(&self, _: Vec<((), ())>) {}
}

/// `YYMAXDEPTH`: the bison parser stack never holds this many states; the
/// push that would reach it fails with "memory exhausted", a syntax error.
const PARSER_STACK_LIMIT: usize = 10000;

/// An open array or object, where its entries start on the parser's
/// value stacks, and how many parser-stack entries it holds.
enum Frame {
    /// `'[' $@ element ','?`
    Array { start: usize, entries: usize },
    /// `'{' $@ (member ',')? key ':'`, the key on the parser's key stack.
    Object { start: usize, entries: usize },
}

struct Parser<'a> {
    scanner: Scanner<'a>,
    /// `parser->depth` (starts at 1) and `max_depth`.
    depth: i32,
    max_depth: i32,
    /// Entries on bison's state stack.
    stack: usize,
}

impl Parser<'_> {
    /// A push onto bison's state stack (a shift, or the reduction of an
    /// empty rule).
    fn push(&mut self) -> Result<(), ErrorCode> {
        self.stack += 1;
        if self.stack >= PARSER_STACK_LIMIT { Err(ErrorCode::Syntax) } else { Ok(()) }
    }

    /// `PHP_JSON_DEPTH_INC` (the mid-rule action after `[` or `{`).
    fn enter(&mut self) -> Result<(), ErrorCode> {
        if self.max_depth != 0 && self.depth >= self.max_depth {
            return Err(ErrorCode::Depth);
        }
        self.depth += 1;
        self.push()
    }
}

/// The entries of `stack` from `start`, moved out in one copy into a buffer
/// of their size (the stack keeps its buffer for the entries to come).
fn tail<T>(stack: &mut Vec<T>, start: usize) -> Vec<T> {
    if start > 0 {
        return stack.split_off(start);
    }
    let mut all = Vec::with_capacity(stack.len());
    all.append(stack);
    all
}

/// `php_json_yyparse`, without recursion: the same tokens are read in the
/// same order and the same error is reported first.
fn parse<B: Build>(json: &[u8], flags: Flags, max_depth: i32, builder: &B) -> Result<B::Value, ParseError> {
    let mut p = Parser {
        scanner: Scanner {
            s: json,
            pos: 0,
            flags,
            keep: builder.text(),
            buf: Vec::new(),
            int: 0,
            double: 0.0,
            text: Text::Raw(b""),
        },
        depth: 1,
        max_depth,
        // State 0.
        stack: 1,
    };
    let mut frames: Vec<Frame> = Vec::new();
    // The key of the member being parsed in each open object, innermost last.
    let mut keys: Vec<Text<'_>> = Vec::new();
    // The elements and members of the open containers, innermost last.
    let mut items: Vec<B::Value> = Vec::new();
    let mut members: Vec<(B::Key, B::Value)> = Vec::with_capacity((json.len() / 16).min(64));
    // The next token, when it was read ahead.
    let mut ahead: Option<Token> = None;
    loop {
        // Parse a value.
        let token = match ahead.take() {
            Some(t) => t,
            None => p.scanner.next()?,
        };
        let mut value = match token {
            Token::LBracket => {
                p.push()?;
                p.enter()?;
                let token = p.scanner.next()?;
                match token {
                    Token::RBracket => {
                        // `elements: %empty`, then `]`.
                        p.push()?;
                        p.push()?;
                        p.depth -= 1;
                        p.stack -= 3;
                        builder.array(Vec::new())
                    }
                    Token::RBrace => {
                        p.push()?;
                        p.push()?;
                        return Err(ErrorCode::StateMismatch.into());
                    }
                    t => {
                        frames.push(Frame::Array { start: items.len(), entries: 2 });
                        ahead = Some(t);
                        continue;
                    }
                }
            }
            Token::LBrace => {
                p.push()?;
                p.enter()?;
                match p.scanner.next()? {
                    Token::RBrace => {
                        // `members: %empty`, then `}`.
                        p.push()?;
                        p.push()?;
                        p.depth -= 1;
                        p.stack -= 3;
                        builder.object(Vec::new())
                    }
                    Token::RBracket => {
                        p.push()?;
                        p.push()?;
                        return Err(ErrorCode::StateMismatch.into());
                    }
                    Token::Str => {
                        // The key, then `:`.
                        let key = p.scanner.take_text();
                        p.push()?;
                        if !matches!(p.scanner.next()?, Token::Colon) {
                            return Err(ErrorCode::Syntax.into());
                        }
                        p.push()?;
                        keys.push(key);
                        frames.push(Frame::Object { start: members.len(), entries: 4 });
                        continue;
                    }
                    _ => return Err(ErrorCode::Syntax.into()),
                }
            }
            Token::RBrace | Token::RBracket | Token::Colon | Token::Comma | Token::End => {
                return Err(ErrorCode::Syntax.into());
            }
            token => {
                p.push()?;
                match p.scanner.scalar(token) {
                    Some(scalar) => builder.scalar(scalar)?,
                    None => builder.scalar(Scalar::Null)?,
                }
            }
        };
        // `value` is complete and occupies one stack entry: close every
        // container it completes.
        loop {
            let Some(frame) = frames.last_mut() else {
                // `start: value EOI`.
                return match p.scanner.next()? {
                    Token::End => Ok(value),
                    _ => Err(ErrorCode::Syntax.into()),
                };
            };
            match frame {
                Frame::Array { start, entries } => {
                    // `element: value` or `element: element ',' value`.
                    p.stack -= *entries - 2;
                    *entries = 3;
                    let start = *start;
                    items.push(value);
                    match p.scanner.next()? {
                        Token::Comma => {
                            p.push()?;
                            *entries = 4;
                            break;
                        }
                        Token::RBracket => {
                            p.push()?;
                            p.depth -= 1;
                            p.stack -= 3;
                            frames.pop();
                            value = builder.array(tail(&mut items, start));
                        }
                        Token::RBrace => {
                            p.push()?;
                            return Err(ErrorCode::StateMismatch.into());
                        }
                        _ => return Err(ErrorCode::Syntax.into()),
                    }
                }
                Frame::Object { start, entries } => {
                    // `member: key ':' value` or `member: member ',' key ':' value`.
                    p.stack -= *entries - 2;
                    *entries = 3;
                    let start = *start;
                    let k = builder.key(keys.pop().unwrap_or(Text::Raw(b"")))?;
                    members.push((k, value));
                    match p.scanner.next()? {
                        Token::Comma => {
                            p.push()?;
                            match p.scanner.next()? {
                                Token::Str => {
                                    p.push()?;
                                    keys.push(p.scanner.take_text());
                                }
                                _ => return Err(ErrorCode::Syntax.into()),
                            }
                            if !matches!(p.scanner.next()?, Token::Colon) {
                                return Err(ErrorCode::Syntax.into());
                            }
                            p.push()?;
                            *entries = 6;
                            break;
                        }
                        Token::RBrace => {
                            p.push()?;
                            p.depth -= 1;
                            p.stack -= 3;
                            frames.pop();
                            value = builder.object(tail(&mut members, start));
                        }
                        Token::RBracket => {
                            p.push()?;
                            return Err(ErrorCode::StateMismatch.into());
                        }
                        _ => return Err(ErrorCode::Syntax.into()),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(j: Json) -> Value {
        Value::from_json(&j)
    }

    fn enc(j: &Json, flags: Flags) -> String {
        encode(&v(j.clone()), flags, DEFAULT_DEPTH).unwrap()
    }

    #[test]
    fn serializes_like_encode() {
        let flags = Flags::UNESCAPED_UNICODE;
        for value in [
            json!({"a": "x/y", "b": 1.0, "c": 1.5, "d": "\u{e9}", "e": "\u{2028}\"\\\n\u{1}<", "f": [1e15, 1e-7, -0.0]}),
            json!(["", "\u{1f600}", 0.1, 100000000000000.0, null, true]),
        ] {
            assert_eq!(to_string(&value, flags).unwrap(), enc(&value, flags), "{value}");
        }
        assert_eq!(to_string(&json!("a/\u{e9}"), Flags::NONE).unwrap(), "\"a\\/\\u00e9\"");
        assert_eq!(to_string(&[1.0f32, 0.1, 1e15], Flags::NONE).unwrap(), "[1,0.1,1000000000000000]");
        assert_eq!(to_string(&[1e15, 1e17, 1e-5, -0.0], Flags::NONE).unwrap(), "[1000000000000000,1.0e+17,1.0e-5,-0]");
    }

    #[test]
    fn encodes_into_a_buffer_as_inside_the_whole() {
        let inner = json!({"a": [1, {"b": "\u{e9}"}], "c": 0.1});
        let mut out = b"[".to_vec();
        encode_into(&mut out, &v(inner.clone()), Flags::UNESCAPED_UNICODE, DEFAULT_DEPTH, 1).unwrap();
        out.push(b']');
        assert_eq!(String::from_utf8(out).unwrap(), enc(&json!([inner]), Flags::UNESCAPED_UNICODE));

        // `[[[1]]]` is three levels deep: a depth of 3 encodes it, 2 does not, and the levels
        // the caller writes count.
        let one = v(json!([1]));
        let mut out = Vec::new();
        assert!(encode_into(&mut out, &one, Flags::NONE, 3, 2).is_ok());
        assert!(matches!(encode_into(&mut out, &one, Flags::NONE, 2, 2), Err(Error::Json(ErrorCode::Depth))));
        let mut out = Vec::new();
        let bad: Value = Value::Str(Str::from(vec![0xff]));
        assert!(matches!(encode_into(&mut out, &bad, Flags::NONE, 8, 0), Err(Error::Json(ErrorCode::Utf8))));
    }

    #[test]
    fn encodes_like_php() {
        assert_eq!(enc(&json!({"a": [], "b": {}, "c": [1, 2]}), Flags::NONE), r#"{"a":[],"b":{},"c":[1,2]}"#);
        assert_eq!(enc(&json!({"0": "x", "1": "y"}), Flags::NONE), r#"["x","y"]"#);
        assert_eq!(enc(&json!("a/\u{e9}\u{1f600}"), Flags::NONE), "\"a\\/\\u00e9\\ud83d\\ude00\"");
        assert_eq!(enc(&json!("a/é"), Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE), r#""a/é""#);
        assert_eq!(enc(&json!(1.0), Flags::PRESERVE_ZERO_FRACTION), "1.0");
        assert_eq!(enc(&json!(0.1), Flags::NONE), "0.1");
        assert_eq!(enc(&json!([1, {}]), Flags::PRETTY_PRINT), "[\n    1,\n    {}\n]");
        assert_eq!(enc(&json!([1]), Flags::FORCE_OBJECT), r#"{"0":1}"#);
    }

    #[test]
    fn encode_errors_like_php() {
        let bad: Value =
            Value::Array([Value::Float(f64::INFINITY), Value::Str(Str::from(vec![0xff]))].into_iter().collect());
        assert_eq!(encode(&bad, Flags::NONE, 512), Err(Error::Json(ErrorCode::Utf8)));
        assert_eq!(
            encode(&bad, Flags::PARTIAL_OUTPUT_ON_ERROR, 512),
            Err(Error::Partial { json: "[0,null]".into(), code: ErrorCode::Utf8 })
        );
        assert_eq!(encode(&v(json!([[1]])), Flags::NONE, 1), Err(Error::Json(ErrorCode::Depth)));
        assert_eq!(encode(&v(json!([[1]])), Flags::NONE, 4294967298), Ok("[[1]]".into()));
    }

    #[test]
    fn decodes_like_php() {
        assert_eq!(decode_value(br#"{"0":1,"1":2}"#, 512, Flags::NONE).unwrap(), json!([1, 2]));
        assert_eq!(decode_value(br#"{"1":1,"0":2}"#, 512, Flags::NONE).unwrap(), json!({"1": 1, "0": 2}));
        assert_eq!(decode_value(b"{}", 512, Flags::NONE).unwrap(), json!([]));
        assert_eq!(decode(b"-0", None, 512, Flags::NONE).unwrap(), Value::Int(0));
        assert_eq!(
            decode(b"9223372036854775808", None, 512, Flags::NONE).unwrap(),
            Value::Float(9223372036854775808.0)
        );
        assert_eq!(decode(b"-9223372036854775808", None, 512, Flags::NONE).unwrap(), Value::Int(i64::MIN));
        let object = decode(br#"{"a":1,"a":2,"b":3}"#, None, 512, Flags::NONE).unwrap();
        assert_eq!(object.to_json(), json!({"a": 2, "b": 3}));
        assert!(matches!(object, Value::Object(_)));
    }

    #[test]
    fn decode_errors_like_php() {
        let code = |s: &[u8], depth: i64| decode(s, Some(true), depth, Flags::NONE).unwrap_err().code();
        assert_eq!(code(b"[\x01", 1), ErrorCode::Depth);
        assert_eq!(code(b"[]", 1), ErrorCode::Depth);
        assert_eq!(code(b"\"abc", 512), ErrorCode::CtrlChar);
        assert_eq!(code(b"1\0", 512), ErrorCode::CtrlChar);
        assert_eq!(code(b"[1}", 512), ErrorCode::StateMismatch);
        assert_eq!(code(b"[1,}", 512), ErrorCode::Syntax);
        assert_eq!(code(br#""\ud800""#, 512), ErrorCode::Utf16);
        assert_eq!(code(b"\xff", 512), ErrorCode::Utf8);
        assert_eq!(code("é".as_bytes(), 512), ErrorCode::Syntax);
        assert_eq!(
            decode(br#"{"\u0000a":1 x"#, Some(false), 512, Flags::NONE),
            Err(Error::Json(ErrorCode::InvalidPropertyName))
        );
        let nest = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(decode(nest(4998).as_bytes(), Some(true), 100000, Flags::NONE).is_ok());
        assert_eq!(code(nest(4999).as_bytes(), 100000), ErrorCode::Syntax);
        assert!(matches!(decode(b"1", None, 0, Flags::NONE), Err(Error::Value(_))));
        assert_eq!(code(b"", 0), ErrorCode::Syntax);
    }
}
