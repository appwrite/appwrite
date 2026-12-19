//! [`Str`]: a PHP string, which is a byte string.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

use bytes::Bytes;

/// The longest string kept inline, without an allocation.
const INLINE: usize = 23;

/// A PHP string: bytes, not necessarily UTF-8.
///
/// Three representations, chosen on construction and invisible otherwise:
/// short strings (up to 23 bytes) are stored inline, string literals borrow
/// their `'static` bytes, and longer strings share a [`Bytes`] buffer, so
/// clones and slices of decoded input never copy.
#[derive(Clone)]
pub struct Str(Repr);

#[derive(Clone)]
enum Repr {
    Inline(Inline),
    Static(&'static [u8]),
    Shared(Bytes),
}

/// An inline string: its bytes, then its length in the last byte. Word
/// aligned, so it is written and copied as whole words: a copy made in
/// pieces and read back whole right after stalls the read.
#[derive(Clone, Copy)]
#[repr(C, align(8))]
struct Inline([u8; INLINE + 1]);

impl Str {
    /// The empty string.
    pub const EMPTY: Str = Str(Repr::Static(b""));

    /// The longest string kept inline, without an allocation.
    pub(crate) const INLINE: usize = INLINE;

    /// A string literal (no allocation, no copy).
    pub const fn from_static(s: &'static str) -> Self {
        Str(Repr::Static(s.as_bytes()))
    }

    /// Static bytes (no allocation, no copy).
    pub const fn from_static_bytes(s: &'static [u8]) -> Self {
        Str(Repr::Static(s))
    }

    /// Shares `b` (short strings are copied inline instead).
    pub fn from_bytes(b: Bytes) -> Self {
        if b.len() <= INLINE { Self::inline(&b) } else { Str(Repr::Shared(b)) }
    }

    /// The bytes of `b` in `range`: shared, or copied inline when short
    /// (without touching `b`'s reference count).
    pub fn share(b: &Bytes, range: std::ops::Range<usize>) -> Self {
        let len = range.len();
        if len > INLINE {
            return Str(Repr::Shared(b.slice(range)));
        }
        // A whole buffer's worth when the input has it: fixed-size copies
        // rather than a variable one (bytes past `len` are never read), the
        // length put in the last word before it is stored.
        match b.get(range.start..range.start + INLINE + 1) {
            Some(window) => {
                let mut buf = [0u8; INLINE + 1];
                buf[..16].copy_from_slice(&window[..16]);
                let mut last = [0u8; 8];
                last.copy_from_slice(&window[16..]);
                let last = u64::from_le_bytes(last) & !(0xff << 56) | (len as u64) << 56;
                buf[16..].copy_from_slice(&last.to_le_bytes());
                Str(Repr::Inline(Inline(buf)))
            }
            None => Self::inline(&b[range]),
        }
    }

    /// Copies `b`.
    pub fn copy_from(b: &[u8]) -> Self {
        if b.len() <= INLINE { Self::inline(b) } else { Str(Repr::Shared(Bytes::copy_from_slice(b))) }
    }

    #[inline]
    fn inline(b: &[u8]) -> Self {
        let n = b.len();
        debug_assert!(n <= INLINE);
        let mut buf = [0u8; INLINE + 1];
        // Two overlapping fixed-size copies instead of a `memcpy` call: short
        // strings are what decoders make most.
        if n >= 16 {
            buf[..16].copy_from_slice(&b[..16]);
            buf[n - 8..n].copy_from_slice(&b[n - 8..]);
        } else if n >= 8 {
            buf[..8].copy_from_slice(&b[..8]);
            buf[n - 8..n].copy_from_slice(&b[n - 8..]);
        } else if n >= 4 {
            buf[..4].copy_from_slice(&b[..4]);
            buf[n - 4..n].copy_from_slice(&b[n - 4..]);
        } else {
            for (d, s) in buf.iter_mut().zip(b) {
                *d = *s;
            }
        }
        buf[INLINE] = n as u8;
        Str(Repr::Inline(Inline(buf)))
    }

    /// The bytes of the string.
    pub fn as_bytes(&self) -> &[u8] {
        match &self.0 {
            Repr::Inline(Inline(buf)) => &buf[..buf[INLINE] as usize],
            Repr::Static(s) => s,
            Repr::Shared(b) => b,
        }
    }

    /// The string as UTF-8 text, when it is valid UTF-8.
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(self.as_bytes()).ok()
    }

    /// The length in bytes.
    pub fn len(&self) -> usize {
        self.as_bytes().len()
    }

    /// Whether the string is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The bytes as a shared buffer (a copy only for inline and static strings).
    pub fn to_bytes(&self) -> Bytes {
        match &self.0 {
            Repr::Shared(b) => b.clone(),
            Repr::Static(s) => Bytes::from_static(s),
            Repr::Inline(_) => Bytes::copy_from_slice(self.as_bytes()),
        }
    }
}

impl Default for Str {
    /// The empty string.
    fn default() -> Self {
        Str::EMPTY
    }
}

impl Deref for Str {
    type Target = [u8];

    /// The bytes of the string.
    fn deref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl AsRef<[u8]> for Str {
    /// The bytes of the string.
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl Borrow<[u8]> for Str {
    /// The bytes of the string, so maps keyed by `Str` can be queried with `&[u8]`.
    fn borrow(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl PartialEq for Str {
    /// Whether both hold the same bytes.
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl Eq for Str {}

impl PartialEq<[u8]> for Str {
    /// Whether the string holds these bytes.
    fn eq(&self, other: &[u8]) -> bool {
        self.as_bytes() == other
    }
}

impl PartialEq<&[u8]> for Str {
    /// Whether the string holds these bytes.
    fn eq(&self, other: &&[u8]) -> bool {
        self.as_bytes() == *other
    }
}

impl<const N: usize> PartialEq<&[u8; N]> for Str {
    /// Whether the string holds these bytes (a byte string literal).
    fn eq(&self, other: &&[u8; N]) -> bool {
        self.as_bytes() == other.as_slice()
    }
}

impl PartialEq<str> for Str {
    /// Whether the string holds the bytes of `other`.
    fn eq(&self, other: &str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl PartialEq<&str> for Str {
    /// Whether the string holds the bytes of `other`.
    fn eq(&self, other: &&str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl PartialOrd for Str {
    /// Byte order, as [`Ord`].
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Byte order (`strcmp`), not PHP's `<=>` (see [`crate::types::Value::cmp_php`]).
impl Ord for Str {
    /// Compares the bytes (`strcmp` order).
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}

/// Hashes like `[u8]`, so maps keyed by `Str` can be queried with `&[u8]`.
impl Hash for Str {
    /// Hashes the bytes, as `[u8]` does.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_bytes().hash(state);
    }
}

impl fmt::Debug for Str {
    /// Writes the string quoted, with invalid UTF-8 replaced.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&String::from_utf8_lossy(self.as_bytes()), f)
    }
}

impl From<&str> for Str {
    /// Copies the bytes of `s`.
    fn from(s: &str) -> Self {
        Str::copy_from(s.as_bytes())
    }
}

impl From<String> for Str {
    /// Takes the bytes of `s`.
    fn from(s: String) -> Self {
        Str::from(s.into_bytes())
    }
}

impl From<&[u8]> for Str {
    /// Copies `s`.
    fn from(s: &[u8]) -> Self {
        Str::copy_from(s)
    }
}

impl From<Vec<u8>> for Str {
    /// Takes `s` (short strings are copied inline).
    fn from(s: Vec<u8>) -> Self {
        if s.len() <= INLINE { Str::inline(&s) } else { Str(Repr::Shared(Bytes::from(s))) }
    }
}

impl From<Bytes> for Str {
    /// Shares `b`, as [`Str::from_bytes`].
    fn from(b: Bytes) -> Self {
        Str::from_bytes(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn representations_are_invisible() {
        let long = "x".repeat(40);
        for s in [Str::from("abc"), Str::from_static("abc"), Str::from_bytes(Bytes::from_static(b"abc"))] {
            assert_eq!(s, *"abc");
            assert_eq!(s.len(), 3);
        }
        assert_eq!(Str::from(long.clone()), Str::from_static(Box::leak(long.into_boxed_str())));
        assert!(Str::EMPTY.is_empty());
        assert_eq!(Str::copy_from(b"\xff").as_str(), None);
    }
}
