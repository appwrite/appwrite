//! The users whose sessions this process is cleaning up ([`Cleanups`]).

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Mutex, MutexGuard};

/// A project's ID and the ID of one of its users.
type Key = (String, String);

/// Lets one cleanup run for a user at a time. A session limit asked for while one runs is left to
/// it: it goes once more over the sessions stored by then.
#[derive(Default)]
pub struct Cleanups(Mutex<HashMap<Key, Option<i64>>>);

/// The running cleanup of one user. Its entry goes with it, however it ends.
pub(crate) struct Cleanup<'a> {
    cleanups: &'a Cleanups,
    key: Key,
    running: bool,
}

impl Cleanups {
    /// Asks for `limit` on the sessions of `project`'s `user`. `None` when a running cleanup takes
    /// it over.
    pub(crate) fn start(&self, project: &str, user: &str, limit: i64) -> Option<Cleanup<'_>> {
        let key = (project.to_owned(), user.to_owned());
        match self.entries().entry(key.clone()) {
            Entry::Occupied(mut asked) => {
                asked.insert(Some(limit));
                None
            }
            Entry::Vacant(entry) => {
                entry.insert(Some(limit));
                Some(Cleanup { cleanups: self, key, running: true })
            }
        }
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<Key, Option<i64>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Cleanup<'_> {
    /// The limit asked for since the last call. `None` ends the cleanup: whoever asks from then on
    /// starts one of their own.
    pub(crate) fn take(&mut self) -> Option<i64> {
        let mut entries = self.cleanups.entries();
        let limit = entries.get_mut(&self.key).and_then(Option::take);
        if limit.is_none() {
            entries.remove(&self.key);
            self.running = false;
        }
        limit
    }
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        if self.running {
            self.cleanups.entries().remove(&self.key);
        }
    }
}
