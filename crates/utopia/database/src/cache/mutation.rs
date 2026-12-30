//! [`Mutation`]: the record of the writes in flight on a collection's cache,
//! whose CAS version is the epoch its entries are cached under.

use std::sync::Arc;
use std::time::Duration;

use php_std::{Array, ArrayKey, Str};
use utopia_cache::Cache;

use super::{Epoch, Unfinished};
use crate::error::{Error, Kind, Result};

/// How many times a change of the record is tried before it is taken as
/// contended.
const ATTEMPTS: u32 = 16;

/// How many lost swaps are tried again at once: a few writers meeting on the
/// record settle without waiting.
const AT_ONCE: u32 = 4;

/// The longest pause after a later lost swap, in milliseconds.
const PAUSE_CAP: u64 = 32;

/// A `Utopia\Cache\Exception\Unavailable`.
fn unavailable(message: String) -> Error {
    Error::new(Kind::CacheUnavailable, message)
}

/// One evictable record holds every writer of a collection; its CAS version
/// is the epoch. A cold record gets a fresh identity; even a writer whose
/// registration was evicted rotates that identity after commit, retiring
/// anything filled while it was in flight.
///
/// The record lives at `<key>#state` as `['owners' => [<token> => <time
/// registered>]]`, byte for byte what PHP stores.
///
/// PHP: `Utopia\Database\Cache\Mutation`.
#[derive(Clone)]
pub struct Mutation {
    cache: Arc<Cache>,
}

impl std::fmt::Debug for Mutation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mutation").finish_non_exhaustive()
    }
}

impl Mutation {
    /// The record of `cache` (`new Mutation($cache)`).
    pub fn new(cache: Arc<Cache>) -> Self {
        Mutation { cache }
    }

    /// The epoch entries of `key` are cached under, or the time the oldest
    /// live writer blocked it (`read()`). Writers older than `timeout`
    /// seconds no longer count.
    pub async fn read(&self, key: &str, timeout: i64) -> Result<Epoch> {
        self.change(key, timeout, None, false).await
    }

    /// Registers `token` as a writer of `key` (`begin()`).
    pub async fn begin(&self, key: &str, token: &str, timeout: i64) -> Result<()> {
        self.change(key, timeout, Some(token), true).await.map(|_| ())
    }

    /// Releases `token`, rotating the record's identity (`finish()`). A
    /// release that fails is remembered ([`Unfinished`]), and the next change
    /// this process makes to the record removes it.
    pub async fn finish(&self, key: &str, token: &str, timeout: i64) -> Result<()> {
        match self.change(key, timeout, Some(token), false).await {
            Ok(_) => Ok(()),
            Err(error) => {
                Unfinished::add(key, token, timeout);
                Err(error)
            }
        }
    }

    /// `change()`.
    async fn change(&self, key: &str, timeout: i64, token: Option<&str>, begin: bool) -> Result<Epoch> {
        let mut unfinished = Unfinished::of(key);
        let record_key = format!("{key}#state");
        let mut optional: Option<Epoch> = None;
        for attempt in 0..ATTEMPTS {
            let snapshot = self.cache.load_versioned(&record_key).await?;
            let mut changed = false;
            let state = match snapshot.value {
                None | Some(php_std::Value::Bool(false)) => {
                    changed = true;
                    None
                }
                Some(value) => Some(value),
            };
            let records = match &state {
                None => Array::new(),
                Some(php_std::Value::Array(state)) => match state.get_str("owners") {
                    Some(php_std::Value::Array(owners)) => owners.clone(),
                    _ => return Err(unavailable(format!("Invalid cache mutation record '{record_key}'"))),
                },
                Some(_) => return Err(unavailable(format!("Invalid cache mutation record '{record_key}'"))),
            };
            let mut epoch = snapshot.version;
            let now = php_std::datetime::time();
            let mut owners: Vec<(String, i64)> = Vec::new();
            let mut stored: Vec<(String, i64)> = Vec::new();
            for (owner, created) in records.iter() {
                // PHP's array keys: a numeric token is an integer key, which
                // `is_string()` refuses.
                let (php_std::types::KeyRef::Str(owner), php_std::Value::Int(created)) = (owner, created) else {
                    return Err(unavailable(format!("Invalid cache writer in '{record_key}'")));
                };
                let owner = String::from_utf8_lossy(owner).into_owned();
                stored.push((owner.clone(), *created));
                if begin || created.wrapping_add(timeout) > now {
                    owners.push((owner, *created));
                } else if token.is_some() {
                    changed = true;
                }
            }
            let held = owners.iter().map(|(_, created)| *created).min();
            let mut releasing = false;
            for left in &unfinished {
                if Some(left.as_str()) != token {
                    owners.retain(|(o, _)| o != left);
                    stored.retain(|(o, _)| o != left);
                    releasing = true;
                }
            }
            if let Some(token) = token {
                if begin {
                    match owners.iter_mut().find(|(o, _)| o == token) {
                        Some(entry) => entry.1 = now,
                        None => owners.push((token.to_owned(), now)),
                    }
                } else {
                    owners.retain(|(o, _)| o != token);
                }
                changed = true;
            }
            if releasing && !changed {
                let blocked = Epoch { value: None, blocked_at: held };
                optional = Some(blocked.clone());
                match self.cache.compare_and_swap(&record_key, &record(&stored), &epoch).await {
                    Ok(Some(version)) => epoch = version,
                    Ok(None) => {
                        pause(attempt).await;
                        continue;
                    }
                    Err(_) => return Ok(blocked),
                }
            } else if changed {
                optional = None;
                match self.cache.compare_and_swap(&record_key, &record(&owners), &epoch).await {
                    Ok(Some(version)) => epoch = version,
                    Ok(None) => {
                        pause(attempt).await;
                        continue;
                    }
                    Err(error) if !releasing => return Err(error.into()),
                    Err(_) => {
                        unfinished.clear();
                        continue;
                    }
                }
            }
            Unfinished::forget(key, &unfinished);
            return Ok(match owners.iter().map(|(_, created)| *created).min() {
                None => Epoch { value: Some(format!("active:{epoch}")), blocked_at: None },
                Some(blocked_at) => Epoch { value: None, blocked_at: Some(blocked_at) },
            });
        }
        if let Some(optional) = optional {
            return Ok(optional);
        }
        Err(unavailable(format!("Cache mutation record kept changing '{record_key}'")))
    }
}

/// Past [`AT_ONCE`] lost swaps, waits a random time, its ceiling doubling with
/// each further one up to [`PAUSE_CAP`], so that the writers which met on the
/// record spread out. Nothing follows the last attempt, so it does not wait.
async fn pause(attempt: u32) {
    if attempt < AT_ONCE || attempt + 1 == ATTEMPTS {
        return;
    }
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    let ceiling = (1u64 << (attempt - AT_ONCE)).min(PAUSE_CAP);
    utopia_async::sleep(Duration::from_millis(1 + u64::from(u32::from_le_bytes(bytes)) % ceiling)).await;
}

/// `['owners' => [<token> => <time registered>]]`.
fn record(owners: &[(String, i64)]) -> php_std::Value {
    let owners: Array = owners
        .iter()
        .map(|(owner, created)| (ArrayKey::Str(Str::from(owner.as_str())), php_std::Value::Int(*created)))
        .collect();
    php_std::Value::Array([(ArrayKey::Str(Str::from("owners")), php_std::Value::Array(owners))].into_iter().collect())
}
