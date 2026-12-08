//! Byte-string functions of `ext/standard/string.c` and `ext/ctype`, plus
//! `crypt()`, `password_hash()` / `password_verify()` and `hash()`.
//!
//! PHP strings are byte strings: every function here takes and returns
//! `&[u8]` / `Vec<u8>`, never assumes UTF-8 and handles invalid UTF-8 like
//! any other byte. Case mapping (`strtolower`, `ucfirst`, `stripos`, ...) is
//! ASCII-only, as in PHP 8.2 and later.
//!
//! Callers holding a `&str` pass `s.as_bytes()`. For valid UTF-8 arguments
//! these keep the result valid UTF-8, so `String::from_utf8` (or
//! `std::str::from_utf8`) on it cannot fail: the case functions, `trim`
//! family with an ASCII character list (such as [`TRIM_CHARACTERS`]),
//! `str_replace`/`strtr_array` with UTF-8 strings, `explode`. Functions that
//! work on single bytes or byte positions (`substr`, `strtr` with non-ASCII
//! bytes) may split a character, as in PHP.
//!
//! Arguments PHP takes as `int` (offsets, lengths) are `i64`, with PHP's
//! negative-offset rules. Results that PHP returns as `false` are `None`.
//! Errors PHP throws are [`Error`], one variant per exception class, with
//! PHP's message.
//!
//! | PHP | Rust |
//! |---|---|
//! | `strtolower`, `strtoupper`, `ucfirst`, `lcfirst`, `ucwords` | [`strtolower`], [`strtoupper`], [`ucfirst`], [`lcfirst`], [`ucwords`] |
//! | `trim`, `ltrim`, `rtrim` | [`trim`], [`ltrim`], [`rtrim`] ([`TRIM_CHARACTERS`] is the default) |
//! | `substr` | [`substr`] |
//! | `stripos` | [`stripos`] |
//! | `str_contains`, `str_starts_with` | [`str_contains`], [`str_starts_with`] |
//! | `strcmp`, `strcasecmp` | [`strcmp`], [`strcasecmp`] |
//! | `str_replace` | [`str_replace`], [`str_replace_array`] |
//! | `strtr` | [`strtr`], [`strtr_array`] |
//! | `explode` | [`explode`] |
//! | `addcslashes`, `stripcslashes` | [`addcslashes`], [`stripcslashes`] |
//! | `strip_tags` (no allowed tags) | [`strip_tags`] |
//! | `escapeshellarg` | [`escapeshellarg`] |
//! | `ctype_alnum`, `ctype_digit`, `ctype_xdigit` | [`ctype_alnum`], [`ctype_digit`], [`ctype_xdigit`] ([`Ctype`] for any value) |
//! | `(string) $value` (`zval_get_string`) | [`to_php_string`] |

use std::borrow::Cow;
use std::fmt;

use serde_json::Value;

use crate::number;

#[cfg(feature = "hash")]
mod hash;
#[cfg(feature = "hash")]
pub use hash::{crypt, hash, md5_hex, password_hash_argon2id, password_hash_bcrypt, password_verify, php_crypt};

/// An exception a PHP string, multibyte, encoding or formatting function
/// throws: one variant per PHP exception class, carrying PHP's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `ValueError`: an argument has a value the function rejects.
    Value(String),
    /// `TypeError`: an argument combination PHP rejects by type.
    Type(String),
    /// `ArgumentCountError`: too few arguments (`sprintf`).
    ArgumentCount(String),
    /// `Error`, e.g. converting a `stdClass` to a string.
    Error(String),
}

impl Error {
    /// The PHP exception class this error corresponds to.
    pub fn php_class(&self) -> &'static str {
        match self {
            Error::Value(_) => "ValueError",
            Error::Type(_) => "TypeError",
            Error::ArgumentCount(_) => "ArgumentCountError",
            Error::Error(_) => "Error",
        }
    }

    /// PHP's exception message.
    pub fn message(&self) -> &str {
        match self {
            Error::Value(m) | Error::Type(m) | Error::ArgumentCount(m) | Error::Error(m) => m,
        }
    }

    /// `zend_argument_value_error()`: `"<function>(): Argument #<n> ($<name>) <what>"`.
    pub(crate) fn argument(function: &str, n: u32, name: &str, what: &str) -> Self {
        Error::Value(format!("{function}(): Argument #{n} (${name}) {what}"))
    }
}

impl fmt::Display for Error {
    /// Writes the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}

// ---------------------------------------------------------------------------
// Case (ASCII only since PHP 8.2)
// ---------------------------------------------------------------------------

/// PHP `strtolower`: ASCII `A-Z` to `a-z`; every other byte unchanged.
/// Borrows when nothing changes. Valid UTF-8 stays valid UTF-8.
pub fn strtolower(s: &[u8]) -> Cow<'_, [u8]> {
    match s.iter().position(u8::is_ascii_uppercase) {
        None => Cow::Borrowed(s),
        Some(_) => Cow::Owned(s.to_ascii_lowercase()),
    }
}

/// PHP `strtoupper`: ASCII `a-z` to `A-Z`; every other byte unchanged.
/// Borrows when nothing changes. Valid UTF-8 stays valid UTF-8.
pub fn strtoupper(s: &[u8]) -> Cow<'_, [u8]> {
    match s.iter().position(u8::is_ascii_lowercase) {
        None => Cow::Borrowed(s),
        Some(_) => Cow::Owned(s.to_ascii_uppercase()),
    }
}

/// PHP `strip_tags($s)` (no allowed tags): drops HTML and PHP tags,
/// comments and NUL bytes; a `<` followed by whitespace is kept as text.
#[cfg(feature = "filter")]
pub fn strip_tags(s: &[u8]) -> Vec<u8> {
    crate::filter::sanitize::strip_tags(s, false)
}

/// PHP `ucfirst`: uppercases the first byte if it is an ASCII letter.
pub fn ucfirst(s: &[u8]) -> Cow<'_, [u8]> {
    match s.first() {
        Some(c) if c.is_ascii_lowercase() => {
            let mut out = s.to_vec();
            out[0] = c.to_ascii_uppercase();
            Cow::Owned(out)
        }
        _ => Cow::Borrowed(s),
    }
}

/// PHP `lcfirst`: lowercases the first byte if it is an ASCII letter.
pub fn lcfirst(s: &[u8]) -> Cow<'_, [u8]> {
    match s.first() {
        Some(c) if c.is_ascii_uppercase() => {
            let mut out = s.to_vec();
            out[0] = c.to_ascii_lowercase();
            Cow::Owned(out)
        }
        _ => Cow::Borrowed(s),
    }
}

/// The default `$separators` of `ucwords`: `" \t\r\n\f\v"`.
pub const UCWORDS_SEPARATORS: &[u8] = b" \t\r\n\x0c\x0b";

/// PHP `ucwords($string, $separators)`: uppercases (ASCII) the first byte
/// and every byte that follows one of `separators`. `separators` accepts
/// `a..z` ranges like [`trim`]. Pass [`UCWORDS_SEPARATORS`] for PHP's default.
///
/// As in PHP, the separator test looks at the previous byte *after* it was
/// uppercased, so `ucwords("aab", "A")` is `"AAB"`.
pub fn ucwords<'a>(s: &'a [u8], separators: &[u8]) -> Cow<'a, [u8]> {
    if s.is_empty() {
        return Cow::Borrowed(s);
    }
    let mask = charmask(separators);
    let mut out = s.to_vec();
    out[0] = out[0].to_ascii_uppercase();
    for i in 1..out.len() {
        if mask[out[i - 1] as usize] {
            out[i] = out[i].to_ascii_uppercase();
        }
    }
    if out == s { Cow::Borrowed(s) } else { Cow::Owned(out) }
}

// ---------------------------------------------------------------------------
// Character masks and trimming
// ---------------------------------------------------------------------------

/// `php_charmask`: the set of bytes a `trim`/`ucwords`/`addcslashes`
/// character list names. `a..z` adds an inclusive range; a malformed range
/// (PHP warns) adds what PHP adds: for `"a.."` that is `a` and the last `.`.
pub fn charmask(chars: &[u8]) -> [bool; 256] {
    let mut mask = [false; 256];
    let len = chars.len();
    let mut i = 0;
    while i < len {
        let c = chars[i];
        if i + 3 < len && chars[i + 1] == b'.' && chars[i + 2] == b'.' && chars[i + 3] >= c {
            for b in c..=chars[i + 3] {
                mask[b as usize] = true;
            }
            i += 4;
        } else if i + 1 < len && chars[i] == b'.' && chars[i + 1] == b'.' {
            // An invalid range: PHP warns and skips this '.' only.
            i += 1;
        } else {
            mask[c as usize] = true;
            i += 1;
        }
    }
    mask
}

/// The default character list of `trim`, `ltrim` and `rtrim`: `" \n\r\t\v\0"`.
pub const TRIM_CHARACTERS: &[u8] = b" \n\r\t\x0b\0";

fn trim_mode<'a>(s: &'a [u8], characters: &[u8], left: bool, right: bool) -> &'a [u8] {
    let mask = charmask(characters);
    let mut start = 0;
    let mut end = s.len();
    if left {
        while start < end && mask[s[start] as usize] {
            start += 1;
        }
    }
    if right {
        while end > start && mask[s[end - 1] as usize] {
            end -= 1;
        }
    }
    &s[start..end]
}

/// PHP `trim($string, $characters)`: strips the bytes of `characters` (with
/// `a..z` ranges, see [`charmask`]) from both ends. Pass [`TRIM_CHARACTERS`]
/// for PHP's default.
pub fn trim<'a>(s: &'a [u8], characters: &[u8]) -> &'a [u8] {
    trim_mode(s, characters, true, true)
}

/// PHP `ltrim($string, $characters)`: like [`trim`], start only.
pub fn ltrim<'a>(s: &'a [u8], characters: &[u8]) -> &'a [u8] {
    trim_mode(s, characters, true, false)
}

/// PHP `rtrim($string, $characters)` (alias `chop`): like [`trim`], end only.
pub fn rtrim<'a>(s: &'a [u8], characters: &[u8]) -> &'a [u8] {
    trim_mode(s, characters, false, true)
}

// ---------------------------------------------------------------------------
// Substrings and searching
// ---------------------------------------------------------------------------

/// PHP `substr($string, $offset, $length)`: a negative `offset` counts from
/// the end; a negative `length` stops that many bytes before the end;
/// `None` takes the rest. Out-of-range values clamp; never fails.
pub fn substr(s: &[u8], offset: i64, length: Option<i64>) -> &[u8] {
    let len = s.len() as u64;
    let from = if offset < 0 {
        len.saturating_sub(offset.unsigned_abs())
    } else if offset as u64 > len {
        return &[];
    } else {
        offset as u64
    };
    let rest = len - from;
    let take = match length {
        None => rest,
        Some(l) if l < 0 => rest.saturating_sub(l.unsigned_abs()),
        Some(l) => (l as u64).min(rest),
    };
    &s[from as usize..(from + take) as usize]
}

/// `php_memnstr`: first occurrence of `needle` in `haystack` (an empty needle
/// matches at 0).
pub(crate) fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > haystack.len() {
        return None;
    }
    if needle.len() == 1 {
        return haystack.iter().position(|&b| b == needle[0]);
    }
    let first = needle[0];
    let last_start = haystack.len() - needle.len();
    let mut i = 0;
    while i <= last_start {
        i += haystack[i..=last_start].iter().position(|&b| b == first)?;
        if &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// `zend_memnrstr`: last occurrence of `needle` that ends at or before the
/// end of `haystack` (an empty needle matches at the end).
pub(crate) fn rfind(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(haystack.len());
    }
    if needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).rev().find(|&i| &haystack[i..i + needle.len()] == needle)
}

/// Case-insensitive (ASCII) [`find`].
fn find_ci(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).find(|&i| haystack[i..i + needle.len()].eq_ignore_ascii_case(needle))
}

fn offset_error(function: &str) -> Error {
    Error::argument(function, 3, "offset", "must be contained in argument #1 ($haystack)")
}

/// The start position for `stripos`: a negative offset counts from
/// the end; anything outside `0..=len` is PHP's `ValueError`.
fn forward_start(function: &str, haystack: &[u8], offset: i64) -> Result<usize, Error> {
    let len = haystack.len() as i64;
    let start = if offset < 0 { offset.saturating_add(len) } else { offset };
    if start < 0 || start > len {
        return Err(offset_error(function));
    }
    Ok(start as usize)
}

/// PHP `stripos($haystack, $needle, $offset)`: byte position of the first
/// ASCII case-insensitive occurrence at or after `offset` (negative: from
/// the end), `None` for `false`. An empty needle matches at the offset.
pub fn stripos(haystack: &[u8], needle: &[u8], offset: i64) -> Result<Option<usize>, Error> {
    let start = forward_start("stripos", haystack, offset)?;
    Ok(find_ci(&haystack[start..], needle).map(|p| p + start))
}

/// PHP `str_contains`.
pub fn str_contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle).is_some()
}

/// PHP `str_starts_with`.
pub fn str_starts_with(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.starts_with(needle)
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------

/// `zend_binary_strcmp`: the difference of the first differing bytes, else
/// -1/0/1 by length.
fn compare_bytes(a: &[u8], b: &[u8], fold: bool) -> i64 {
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = if fold { (x.to_ascii_lowercase(), y.to_ascii_lowercase()) } else { (x, y) };
        if x != y {
            return x as i64 - y as i64;
        }
    }
    (a.len() as i64 - b.len() as i64).signum()
}

/// PHP `strcmp`: the byte difference at the first mismatch (`"a"` vs `"c"`
/// is `-2`), else `-1`, `0` or `1` by length.
pub fn strcmp(a: &[u8], b: &[u8]) -> i64 {
    compare_bytes(a, b, false)
}

/// PHP `strcasecmp`: [`strcmp`] on ASCII-lowercased bytes.
pub fn strcasecmp(a: &[u8], b: &[u8]) -> i64 {
    compare_bytes(a, b, true)
}

// ---------------------------------------------------------------------------
// Replacement
// ---------------------------------------------------------------------------

/// Replaces every non-overlapping occurrence (left to right) and counts them.
fn replace_all<'a>(subject: Cow<'a, [u8]>, search: &[u8], replace: &[u8], fold: bool) -> (Cow<'a, [u8]>, usize) {
    if search.is_empty() || search.len() > subject.len() {
        return (subject, 0);
    }
    let lowered;
    let (hay, needle): (&[u8], Cow<'_, [u8]>) = if fold {
        lowered = subject.to_ascii_lowercase();
        (&lowered, Cow::Owned(search.to_ascii_lowercase()))
    } else {
        (&subject, Cow::Borrowed(search))
    };
    let mut out: Option<Vec<u8>> = None;
    let mut count = 0;
    let mut p = 0;
    while let Some(i) = find(&hay[p..], &needle) {
        let o = out.get_or_insert_with(|| Vec::with_capacity(subject.len()));
        o.extend_from_slice(&subject[p..p + i]);
        o.extend_from_slice(replace);
        count += 1;
        p += i + needle.len();
    }
    match out {
        None => (subject, 0),
        Some(mut o) => {
            o.extend_from_slice(&subject[p..]);
            (Cow::Owned(o), count)
        }
    }
}

/// PHP `str_replace($search, $replace, $subject, $count)` with string
/// arguments: replaces every occurrence of `search` (left to right, not
/// overlapping) and returns the result with `$count`. An empty `search`
/// changes nothing. Valid UTF-8 arguments give valid UTF-8.
pub fn str_replace<'a>(search: &[u8], replace: &[u8], subject: &'a [u8]) -> (Cow<'a, [u8]>, usize) {
    replace_all(Cow::Borrowed(subject), search, replace, false)
}

/// The `$replace` of an array-`$search` `str_replace`.
#[derive(Debug, Clone, Copy)]
pub enum Replace<'a> {
    /// A string: every search string is replaced by it.
    All(&'a [u8]),
    /// An array: the n-th search string is replaced by the n-th element (in
    /// iteration order), or by `""` once the array runs out.
    Each(&'a [&'a [u8]]),
}

/// PHP `str_replace` / `str_ireplace` with an array `$search`: applies each
/// search/replacement pair in turn to the result of the previous one, skipping
/// empty search strings, and returns the total count. The array forms of
/// `$subject` apply this to each element (keys kept, counts summed); a string
/// `$search` with an array `$replace` is a `TypeError` in PHP and cannot be
/// expressed here.
pub fn str_replace_array<'a>(
    search: &[&[u8]],
    replace: Replace<'_>,
    subject: &'a [u8],
    case_insensitive: bool,
) -> (Cow<'a, [u8]>, usize) {
    let mut out = Cow::Borrowed(subject);
    let mut total = 0;
    for (i, s) in search.iter().enumerate() {
        let r: &[u8] = match replace {
            Replace::All(r) => r,
            Replace::Each(list) => list.get(i).copied().unwrap_or(b""),
        };
        if s.is_empty() {
            continue;
        }
        let (next, n) = replace_all(out, s, r, case_insensitive);
        out = next;
        total += n;
    }
    (out, total)
}

/// PHP `strtr($string, $from, $to)`: translates each byte of `from` to the
/// byte at the same position of `to`, ignoring the extra bytes of the longer
/// one. When a byte appears twice in `from`, the last one wins.
pub fn strtr<'a>(s: &'a [u8], from: &[u8], to: &[u8]) -> Cow<'a, [u8]> {
    let n = from.len().min(to.len());
    if s.is_empty() || n == 0 {
        return Cow::Borrowed(s);
    }
    let mut table: [u8; 256] = std::array::from_fn(|i| i as u8);
    for i in 0..n {
        table[from[i] as usize] = to[i];
    }
    if s.iter().all(|&b| table[b as usize] == b) {
        return Cow::Borrowed(s);
    }
    Cow::Owned(s.iter().map(|&b| table[b as usize]).collect())
}

/// Up to this many pairs, [`strtr_array`] compares keys in place instead of
/// building a hash map.
const STRTR_SMALL: usize = 8;

/// [`strtr_array`] for a few pairs, without allocating a table: the pairs
/// (the last of a repeated key) on the stack, and at each position the
/// longest key that starts there.
fn strtr_small<'a>(s: &'a [u8], pairs: &[(&[u8], &[u8])]) -> Cow<'a, [u8]> {
    let mut table: [(&[u8], &[u8]); STRTR_SMALL] = [(&[], &[]); STRTR_SMALL];
    let mut n = 0;
    for &(k, v) in pairs {
        if k.is_empty() || k.len() > s.len() {
            continue;
        }
        match table[..n].iter_mut().find(|e| e.0 == k) {
            Some(slot) => slot.1 = v,
            None => {
                table[n] = (k, v);
                n += 1;
            }
        }
    }
    let table = &table[..n];
    let Some(minlen) = table.iter().map(|e| e.0.len()).min() else { return Cow::Borrowed(s) };
    let mut out: Option<Vec<u8>> = None;
    let (mut pos, mut old) = (0, 0);
    while pos + minlen <= s.len() {
        let rest = &s[pos..];
        let best = table.iter().filter(|e| rest.starts_with(e.0)).max_by_key(|e| e.0.len());
        match best {
            Some(&(k, v)) => {
                let o = out.get_or_insert_with(|| Vec::with_capacity(s.len() + v.len()));
                o.extend_from_slice(&s[old..pos]);
                o.extend_from_slice(v);
                pos += k.len();
                old = pos;
            }
            None => pos += 1,
        }
    }
    match out {
        None => Cow::Borrowed(s),
        Some(mut o) => {
            o.extend_from_slice(&s[old..]);
            Cow::Owned(o)
        }
    }
}

/// PHP `strtr($string, $replace_pairs)`: at each position replaces the
/// longest key that matches, then continues after it; replaced text is never
/// rescanned. Empty keys are ignored (PHP warns). `pairs` is the array in
/// order, keys as PHP strings (integer keys as their decimal form); when a
/// key repeats, the last pair wins, as in a PHP array.
pub fn strtr_array<'a>(s: &'a [u8], pairs: &[(&[u8], &[u8])]) -> Cow<'a, [u8]> {
    if s.is_empty() || pairs.is_empty() {
        return Cow::Borrowed(s);
    }
    if pairs.len() <= STRTR_SMALL {
        return strtr_small(s, pairs);
    }
    let mut map: std::collections::HashMap<&[u8], &[u8]> = std::collections::HashMap::with_capacity(pairs.len());
    let (mut minlen, mut maxlen) = (usize::MAX, 0);
    for (k, v) in pairs {
        map.insert(k, v);
    }
    for k in map.keys() {
        if k.is_empty() || k.len() > s.len() {
            continue;
        }
        minlen = minlen.min(k.len());
        maxlen = maxlen.max(k.len());
    }
    if minlen > maxlen {
        return Cow::Borrowed(s);
    }
    let mut out: Option<Vec<u8>> = None;
    let (mut pos, mut old) = (0, 0);
    while pos + minlen <= s.len() {
        let mut len = maxlen.min(s.len() - pos);
        let mut matched = false;
        while len >= minlen {
            if let Some(v) = map.get(&s[pos..pos + len]) {
                let o = out.get_or_insert_with(|| Vec::with_capacity(s.len()));
                o.extend_from_slice(&s[old..pos]);
                o.extend_from_slice(v);
                old = pos + len;
                pos = old;
                matched = true;
                break;
            }
            len -= 1;
        }
        if !matched {
            pos += 1;
        }
    }
    match out {
        None => Cow::Borrowed(s),
        Some(mut o) => {
            o.extend_from_slice(&s[old..]);
            Cow::Owned(o)
        }
    }
}

// ---------------------------------------------------------------------------
// Splitting and joining
// ---------------------------------------------------------------------------

/// `explode`'s default `$limit` (`PHP_INT_MAX`): no limit.
pub const NO_LIMIT: i64 = i64::MAX;

/// PHP `explode($separator, $string, $limit)`: the pieces between occurrences
/// of `separator`. A positive `limit` returns at most that many pieces (the
/// last holds the rest); a negative one drops that many pieces from the end;
/// `0` is `1`. An empty string gives `[""]` (or `[]` for a negative limit).
pub fn explode<'a>(separator: &[u8], s: &'a [u8], limit: i64) -> Result<Vec<&'a [u8]>, Error> {
    if separator.is_empty() {
        return Err(Error::argument("explode", 1, "separator", "must not be empty"));
    }
    if s.is_empty() {
        return Ok(if limit >= 0 { vec![s] } else { Vec::new() });
    }
    if limit > 1 {
        let mut out = Vec::new();
        let mut p = 0;
        let mut remaining = limit;
        while let Some(i) = find(&s[p..], separator) {
            out.push(&s[p..p + i]);
            p += i + separator.len();
            remaining -= 1;
            if remaining <= 1 {
                break;
            }
        }
        out.push(&s[p..]);
        Ok(out)
    } else if limit < 0 {
        let mut pieces = Vec::new();
        let mut p = 0;
        while let Some(i) = find(&s[p..], separator) {
            pieces.push(&s[p..p + i]);
            p += i + separator.len();
        }
        if pieces.is_empty() {
            return Ok(Vec::new());
        }
        pieces.push(&s[p..]);
        let keep = (pieces.len() as i64).saturating_add(limit).max(0) as usize;
        pieces.truncate(keep);
        Ok(pieces)
    } else {
        Ok(vec![s])
    }
}

/// PHP's string conversion of a value as string functions perform it
/// (`zval_get_string`): `null` and `false` are `""`, `true` is `"1"`,
/// integers in decimal, floats at the `precision` setting ([`number::to_string`]),
/// arrays `"Array"` (PHP also warns). A `stdClass` (an empty JSON object)
/// has no string form: PHP's `Error`.
pub fn to_php_string(value: &Value) -> Result<Cow<'_, str>, Error> {
    Ok(match value {
        Value::Null | Value::Bool(false) => Cow::Borrowed(""),
        Value::Bool(true) => Cow::Borrowed("1"),
        Value::Number(n) => Cow::Owned(match crate::value::json_number(n) {
            crate::value::Number::Int(i) => i.to_string(),
            crate::value::Number::Float(f) => number::to_string(f),
        }),
        Value::String(s) => Cow::Borrowed(s.as_str()),
        Value::Array(_) => Cow::Borrowed("Array"),
        Value::Object(o) if o.is_empty() => {
            return Err(Error::Error("Object of class stdClass could not be converted to string".into()));
        }
        Value::Object(_) => Cow::Borrowed("Array"),
    })
}

/// PHP `escapeshellarg($arg)` on Unix: the argument between single quotes,
/// each `'` written as `'\''`, so a POSIX shell reads it back as one word.
///
/// Bytes are read as multibyte characters of the locale PHP runs in
/// (`C.UTF-8`, PHP's default since 8.0): a valid UTF-8 character is copied
/// whole, and a byte that does not start one is dropped (`mblen()` fails on
/// it). A NUL byte raises `ValueError`, as in PHP.
///
/// ```
/// use php_std::string::escapeshellarg;
///
/// assert_eq!(escapeshellarg(b"it's").unwrap(), b"'it'\\''s'");
/// assert_eq!(escapeshellarg(b"caf\xc3\xa9\xff").unwrap(), "'caf\u{e9}'".as_bytes());
/// assert_eq!(escapeshellarg(b"a\0b").unwrap_err().php_class(), "ValueError");
/// ```
pub fn escapeshellarg(arg: &[u8]) -> Result<Vec<u8>, Error> {
    if arg.contains(&0) {
        return Err(Error::argument("escapeshellarg", 1, "arg", "must not contain any null bytes"));
    }
    let mut out = Vec::with_capacity(arg.len() + 2);
    out.push(b'\'');
    for chunk in arg.utf8_chunks() {
        for &b in chunk.valid().as_bytes() {
            if b == b'\'' {
                out.extend_from_slice(b"'\\''");
            } else {
                out.push(b);
            }
        }
    }
    out.push(b'\'');
    Ok(out)
}

/// PHP `addcslashes($string, $characters)`: backslash-escapes the bytes of
/// `characters` (with `a..z` ranges); those outside printable ASCII become
/// `\n`, `\t`, `\r`, `\a`, `\v`, `\b`, `\f` or a 3-digit octal escape.
pub fn addcslashes<'a>(s: &'a [u8], characters: &[u8]) -> Cow<'a, [u8]> {
    if s.is_empty() || characters.is_empty() {
        return Cow::Borrowed(s);
    }
    let mask = charmask(characters);
    let mut out = Vec::with_capacity(s.len() * 2);
    for &c in s {
        if mask[c as usize] {
            out.push(b'\\');
            if !(32..=126).contains(&c) {
                match c {
                    b'\n' => out.push(b'n'),
                    b'\t' => out.push(b't'),
                    b'\r' => out.push(b'r'),
                    0x07 => out.push(b'a'),
                    0x0b => out.push(b'v'),
                    0x08 => out.push(b'b'),
                    0x0c => out.push(b'f'),
                    _ => out.extend_from_slice(format!("{c:03o}").as_bytes()),
                }
                continue;
            }
        }
        out.push(c);
    }
    Cow::Owned(out)
}

/// PHP `stripcslashes`: decodes C-style escapes (`\n`, `\t`, `\xhh`, `\ooo`,
/// ...); an unknown escape yields the escaped byte.
pub fn stripcslashes(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let end = s.len();
    let mut i = 0;
    while i < end {
        if s[i] == b'\\' && i + 1 < end {
            i += 1;
            match s[i] {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b'a' => out.push(0x07),
                b't' => out.push(b'\t'),
                b'v' => out.push(0x0b),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0c),
                b'\\' => out.push(b'\\'),
                b'x' if i + 1 < end && s[i + 1].is_ascii_hexdigit() => {
                    let mut v = hex_value(s[i + 1]);
                    i += 1;
                    if i + 1 < end && s[i + 1].is_ascii_hexdigit() {
                        v = v * 16 + hex_value(s[i + 1]);
                        i += 1;
                    }
                    out.push(v);
                }
                _ => {
                    let start = i;
                    let mut v: u32 = 0;
                    while i < end && (b'0'..=b'7').contains(&s[i]) && i - start < 3 {
                        v = v * 8 + (s[i] - b'0') as u32;
                        i += 1;
                    }
                    if i > start {
                        out.push(v as u8);
                        i -= 1;
                    } else {
                        out.push(s[i]);
                    }
                }
            }
        } else {
            out.push(s[i]);
        }
        i += 1;
    }
    out
}

pub(crate) fn hex_value(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => c - b'A' + 10,
    }
}

// ---------------------------------------------------------------------------
// ctype (C locale)
// ---------------------------------------------------------------------------

fn ctype(s: &[u8], f: impl Fn(u8) -> bool) -> bool {
    !s.is_empty() && s.iter().all(|&c| f(c))
}

/// A `ctype_*` function, for calls with a value that may not be a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctype {
    /// `ctype_alnum()`: letters and digits.
    Alnum,
    /// `ctype_digit()`: decimal digits.
    Digit,
    /// `ctype_xdigit()`: hexadecimal digits.
    Xdigit,
}

impl Ctype {
    /// The function on a string (the supported call).
    pub fn on_bytes(self, s: &[u8]) -> bool {
        match self {
            Ctype::Alnum => ctype_alnum(s),
            Ctype::Digit => ctype_digit(s),
            Ctype::Xdigit => ctype_xdigit(s),
        }
    }

    /// The function on an integer (deprecated in PHP 8.1, still supported):
    /// -128..=255 is a character code (negatives + 256); a larger integer is
    /// true, as every class here contains digits (`ext/ctype`'s
    /// `allow_digits`), and a smaller one false (none contains `-`).
    pub fn on_int(self, n: i64) -> bool {
        match n {
            0..=255 => self.on_bytes(&[n as u8]),
            -128..=-1 => self.on_bytes(&[(n + 256) as u8]),
            _ => n > 0,
        }
    }
}

/// PHP `ctype_alnum` on a string: non-empty and all ASCII letters or digits.
pub fn ctype_alnum(s: &[u8]) -> bool {
    ctype(s, |c| c.is_ascii_alphanumeric())
}

/// PHP `ctype_digit` on a string: non-empty and all `0-9`.
pub fn ctype_digit(s: &[u8]) -> bool {
    ctype(s, |c| c.is_ascii_digit())
}

/// PHP `ctype_xdigit` on a string: non-empty and all hexadecimal digits.
pub fn ctype_xdigit(s: &[u8]) -> bool {
    ctype(s, |c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_with_ranges() {
        assert_eq!(trim(b"  abc  ", TRIM_CHARACTERS), b"abc");
        assert_eq!(trim(b"abcxyz", b"a..c"), b"xyz");
        assert_eq!(trim(b"a..", b"a.."), b"");
        assert_eq!(rtrim(b"1.500", b"0"), b"1.5");
    }

    #[test]
    fn substr_like_php() {
        assert_eq!(substr(b"abcdef", -2, None), b"ef");
        assert_eq!(substr(b"abcdef", 1, Some(-1)), b"bcde");
        assert_eq!(substr(b"abc", 5, None), b"");
        assert_eq!(substr(b"abc", i64::MIN, Some(i64::MIN)), b"");
    }

    #[test]
    fn explode_limits() {
        assert_eq!(explode(b",", b"a,b,c", 2).unwrap(), vec![&b"a"[..], b"b,c"]);
        assert_eq!(explode(b",", b"a,b,c", -1).unwrap(), vec![&b"a"[..], b"b"]);
        assert_eq!(explode(b",", b"abc", -1).unwrap(), Vec::<&[u8]>::new());
        assert!(explode(b"", b"a", 1).is_err());
    }

    #[test]
    fn replaces_and_counts() {
        assert_eq!(str_replace(b"a", b"bb", b"aXa"), (Cow::Owned(b"bbXbb".to_vec()), 2));
        let (r, n) = str_replace_array(&[b"a", b"b"], Replace::All(b"b"), b"ab", false);
        assert_eq!((r.as_ref(), n), (&b"bb"[..], 3));
    }

    #[test]
    fn strtr_longest_first() {
        let r = strtr_array(b"Hi all", &[(b"Hi", b"Hello"), (b"Hi all", b"Hey"), (b"a", b"A")]);
        assert_eq!(r.as_ref(), b"Hey");
    }

    #[test]
    fn compares_like_php() {
        assert_eq!(strcmp(b"a", b"c"), -2);
        assert_eq!(strcmp(b"ab", b"abcd"), -1);
        assert_eq!(strcasecmp(b"HELLO", b"hello"), 0);
    }
}
