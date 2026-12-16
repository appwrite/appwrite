//! What reads keep of the definitions they build on: at most a number of
//! entries, the least recently used dropped first, and none left unused for
//! longer than [`MAX_IDLE`].

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lru::LruCache;

/// How long an entry is kept without a read using it.
pub(crate) const MAX_IDLE: Duration = Duration::from_secs(60);

/// Whether the process-wide in-memory model memos retain entries.
static ENABLED: AtomicBool = AtomicBool::new(true);

/// Whether the process-wide in-memory model memos are enabled.
pub(crate) fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Enables or disables the process-wide in-memory model memos.
pub(crate) fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

/// Entries by key, each with when a read last used it.
pub(crate) struct Memo<V> {
    entries: LruCache<String, (Instant, V), foldhash::fast::RandomState>,
}

impl<V> Memo<V> {
    /// A memo of at most `capacity` entries (at least one).
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            entries: LruCache::with_hasher(
                NonZeroUsize::new(capacity).unwrap_or(NonZeroUsize::MIN),
                Default::default(),
            ),
        }
    }

    /// The entry under `key`, now the most recently used.
    pub(crate) fn get(&mut self, key: &str) -> Option<&mut V> {
        if !is_enabled() {
            if !self.entries.is_empty() {
                self.entries.clear();
            }
            return None;
        }
        let now = Instant::now();
        self.expire(now);
        let (used, value) = self.entries.get_mut(key)?;
        *used = now;
        Some(value)
    }

    /// Keeps `value` under `key`, in place of the least recently used entry
    /// when the memo is full.
    pub(crate) fn insert(&mut self, key: String, value: V) {
        if !is_enabled() {
            if !self.entries.is_empty() {
                self.entries.clear();
            }
            return;
        }
        let now = Instant::now();
        self.expire(now);
        self.entries.put(key, (now, value));
    }

    /// Drops every entry.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Drops the entries `keep` refuses.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&V) -> bool) {
        let dropped: Vec<String> =
            self.entries.iter().filter(|(_, (_, value))| !keep(value)).map(|(key, _)| key.clone()).collect();
        for key in dropped {
            self.entries.pop(&key);
        }
    }

    /// The number of entries.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Drops the entries unused for longer than [`MAX_IDLE`] at `now`.
    fn expire(&mut self, now: Instant) {
        while let Some((_, (used, _))) = self.entries.peek_lru()
            && now.saturating_duration_since(*used) > MAX_IDLE
        {
            self.entries.pop_lru();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_memo_drops_the_least_recently_used_entry() {
        let mut memo = Memo::new(2);
        memo.insert("a".to_owned(), 1);
        memo.insert("b".to_owned(), 2);
        assert_eq!(memo.get("a"), Some(&mut 1));
        memo.insert("c".to_owned(), 3);
        assert_eq!(memo.get("b"), None);
        assert_eq!(memo.get("a"), Some(&mut 1));
        assert_eq!(memo.get("c"), Some(&mut 3));
        assert_eq!(memo.len(), 2);
    }

    #[test]
    fn an_entry_left_unused_is_dropped() {
        let mut memo = Memo::new(4);
        memo.insert("old".to_owned(), 1);
        memo.insert("used".to_owned(), 2);
        let long_ago = Instant::now() - MAX_IDLE - Duration::from_secs(1);
        memo.entries.peek_mut("old").unwrap().0 = long_ago;
        assert_eq!(memo.get("used"), Some(&mut 2));
        assert_eq!(memo.get("old"), None);
        assert_eq!(memo.len(), 1);
    }

    #[test]
    fn retain_drops_the_entries_refused() {
        let mut memo = Memo::new(4);
        for (key, value) in [("a", 1), ("b", 2), ("c", 3)] {
            memo.insert(key.to_owned(), value);
        }
        memo.retain(|v| *v != 2);
        assert_eq!(memo.len(), 2);
        assert_eq!(memo.get("b"), None);
        assert_eq!(memo.get("c"), Some(&mut 3));
    }

    #[test]
    fn a_memo_of_no_capacity_keeps_one_entry() {
        let mut memo = Memo::new(0);
        memo.insert("a".to_owned(), 1);
        memo.insert("b".to_owned(), 2);
        assert_eq!(memo.get("a"), None);
        assert_eq!(memo.get("b"), Some(&mut 2));
    }
}
