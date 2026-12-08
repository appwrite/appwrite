//! [`Unfinished`]: the writers this process could not release.

use std::collections::HashMap;
#[cfg(not(test))]
use std::sync::{LazyLock, Mutex};

/// The expiry of each token by the record that holds it, in the order PHP's
/// arrays keep them, and when they were last swept.
#[derive(Default)]
struct State {
    tokens: HashMap<String, Vec<(String, i64)>>,
    swept_at: i64,
}

#[cfg(not(test))]
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

/// Runs `f` on the process's state, as PHP's statics are per process.
#[cfg(not(test))]
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()))
}

// Tests run in parallel threads of one process: each keeps its own state.
#[cfg(test)]
thread_local! {
    static STATE: std::cell::RefCell<State> = std::cell::RefCell::default();
}

#[cfg(test)]
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

/// Writers whose registration this process could not remove when they
/// finished, by the record that still holds them. Every later change to that
/// record removes them, so a cache that recovers stops blocking the
/// collection on the next access to it instead of when the writer times out.
///
/// PHP: `Utopia\Database\Cache\Unfinished` (static, per process).
pub struct Unfinished;

impl Unfinished {
    /// Remembers `token` of `key` for `timeout` seconds (`add()`), sweeping
    /// expired tokens at most once a second.
    pub fn add(key: &str, token: &str, timeout: i64) {
        let now = php_std::datetime::time();
        with(|state| {
            let tokens = state.tokens.entry(key.to_owned()).or_default();
            let expiry = now.wrapping_add(timeout);
            match tokens.iter_mut().find(|(t, _)| t == token) {
                Some(entry) => entry.1 = expiry,
                None => tokens.push((token.to_owned(), expiry)),
            }
            if state.swept_at == now {
                return;
            }
            state.swept_at = now;
            state.tokens.retain(|_, tokens| {
                tokens.retain(|(_, expiry)| *expiry > now);
                !tokens.is_empty()
            });
        })
    }

    /// The unexpired tokens of `key` (`of()`).
    pub fn of(key: &str) -> Vec<String> {
        let now = php_std::datetime::time();
        with(|state| {
            let Some(tokens) = state.tokens.get_mut(key) else { return Vec::new() };
            tokens.retain(|(_, expiry)| *expiry > now);
            if tokens.is_empty() {
                state.tokens.remove(key);
                return Vec::new();
            }
            tokens.iter().map(|(token, _)| token.clone()).collect()
        })
    }

    /// Drops `tokens` of `key` (`forget()`).
    pub fn forget(key: &str, tokens: &[String]) {
        with(|state| {
            if let Some(held) = state.tokens.get_mut(key) {
                held.retain(|(token, _)| !tokens.contains(token));
                if held.is_empty() {
                    state.tokens.remove(key);
                }
            }
        })
    }

    /// How many tokens are remembered (`count()`).
    pub fn count() -> usize {
        with(|state| state.tokens.values().map(Vec::len).sum())
    }

    /// Forgets every token (`reset()`).
    pub fn reset() {
        with(|state| {
            state.tokens.clear();
            state.swept_at = 0;
        })
    }
}
