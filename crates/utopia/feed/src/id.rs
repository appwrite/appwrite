//! Monotonic `{ms}-{seq}` feed event IDs, matching `Utopia\Feed\Id`.

use crate::{Error, Result};

/// Returns `true` when `id` matches `^\d+-\d+$` and both components fit in `u64`.
pub fn is_valid(id: &str) -> bool {
    decode(id).is_ok()
}

/// Formats `(timestamp, sequence)` as `{timestamp}-{sequence}`.
pub fn encode(timestamp: u64, sequence: u64) -> String {
    format!("{timestamp}-{sequence}")
}

/// Parses a `{timestamp}-{sequence}` event ID.
pub fn decode(id: &str) -> Result<(u64, u64)> {
    let Some((ts, seq)) = id.split_once('-') else {
        return Err(Error::Invalid(format!("Invalid feed event id: {id}")));
    };
    if ts.is_empty()
        || seq.is_empty()
        || !ts.bytes().all(|b| b.is_ascii_digit())
        || !seq.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(Error::Invalid(format!("Invalid feed event id: {id}")));
    }
    let timestamp = ts.parse::<u64>().map_err(|_| Error::Invalid(format!("Invalid feed event id: {id}")))?;
    let sequence = seq.parse::<u64>().map_err(|_| Error::Invalid(format!("Invalid feed event id: {id}")))?;
    Ok((timestamp, sequence))
}

/// Returns the smallest ID strictly greater than `id` (`{timestamp}-{sequence + 1}`), matching
/// `Utopia\Feed\Id::after()`.
pub fn after(id: &str) -> Result<String> {
    let (timestamp, sequence) = decode(id)?;
    let next =
        sequence.checked_add(1).ok_or_else(|| Error::Invalid(format!("Feed event id sequence overflow: {id}")))?;
    Ok(encode(timestamp, next))
}
