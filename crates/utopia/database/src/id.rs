//! Document identifiers: [`unique`] generates one, [`custom`] takes one given.
//!
//! PHP: `Utopia\Database\Id`.

use crate::error::{Error, Result};

/// The random hex characters [`unique`] appends to the time-based part.
pub const PADDING: i64 = 7;

/// A new unique ID: 13 hex characters of the current time (`uniqid()`),
/// then [`PADDING`] random hex characters (20 characters in all).
///
/// ```
/// use utopia_database::id;
///
/// let id = id::unique().unwrap();
/// assert_eq!(id.len(), 20);
/// assert!(id.bytes().all(|c| c.is_ascii_hexdigit()));
/// ```
///
/// PHP: `ID::unique()`.
pub fn unique() -> Result<String> {
    #[cfg(feature = "engine")]
    if let Some(id) = scripted::next() {
        return Ok(id);
    }
    unique_padded(PADDING)
}

/// Runs `future` with [`unique`] handing out `ids` in order, then new ones
/// once they are used up: a write run again gets the ids it got the first
/// time. Tasks the future spawns are outside it.
///
/// ```
/// # utopia_async::Runtime::new().unwrap().block_on(async {
/// use utopia_database::id;
///
/// let ids = id::scripted(vec!["first".to_owned()], async { (id::unique().unwrap(), id::unique().unwrap()) }).await;
/// assert_eq!(ids.0, "first");
/// assert_eq!(ids.1.len(), 20);
/// # });
/// ```
///
/// Rust only.
#[cfg(feature = "engine")]
pub async fn scripted<F: std::future::Future>(ids: Vec<String>, future: F) -> F::Output {
    scripted::IDS.scope(std::sync::Mutex::new(ids.into()), future).await
}

#[cfg(feature = "engine")]
mod scripted {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    utopia_async::task_local! {
        pub(super) static IDS: Mutex<VecDeque<String>>;
    }

    pub(super) fn next() -> Option<String> {
        IDS.try_with(|ids| ids.lock().unwrap_or_else(|e| e.into_inner()).pop_front()).ok().flatten()
    }
}

/// A new unique ID with `padding` random hex characters after the 13 of
/// `uniqid()` (none when `padding` is 0 or less).
///
/// Fails like PHP when the system cannot provide random bytes.
///
/// PHP: `ID::unique($padding)`.
pub fn unique_padded(padding: i64) -> Result<String> {
    let mut id = php_std::system::uniqid("", false);
    if padding > 0 {
        // One random byte is two hex characters: max(1, ceil(padding / 2)) bytes.
        let len = usize::try_from(padding / 2 + padding % 2)
            .map_err(|_| Error::database("Could not gather sufficient random data"))?;
        let mut bytes = vec![0u8; len.max(1)];
        getrandom::fill(&mut bytes).map_err(|_| Error::database("Could not gather sufficient random data"))?;
        let hex = hex::encode(bytes);
        id.push_str(&hex[..hex.len().min(padding as usize)]);
    }
    Ok(id)
}

/// An ID given by the caller, as it is.
///
/// PHP: `ID::custom($id)`.
pub fn custom(id: impl Into<String>) -> String {
    id.into()
}
