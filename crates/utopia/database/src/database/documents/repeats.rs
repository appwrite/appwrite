//! Purges of written documents that failed after their commit, made again in the background.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use utopia_async::time::{Duration, Instant};
use utopia_cache::Cache;

use super::super::warning;
use super::cached::create_document_cache_token;
use crate::cache::Mutation;
use crate::error::Result;

/// The pause between two attempts while purges wait.
const PAUSE: Duration = Duration::from_secs(1);

/// How long a document waits before its collection's epoch is retired in its place. A definition
/// has none and waits on.
const PATIENCE: Duration = Duration::from_secs(600);

/// How many documents wait at a time before the epoch of a further one's collection is retired in
/// its place.
const DOCUMENTS: usize = 4096;

/// What a purge clears.
#[derive(Clone, PartialEq)]
enum Subject {
    /// The document cached under this key.
    Document(String),
    /// Every cached document of the collection, by the key of its definition, which carries its epoch.
    Collection(String),
}

/// A purge of a written document that is still to be made.
#[derive(Clone)]
pub(crate) struct Purge {
    cache: Arc<Cache>,
    subject: Subject,
    collection_key: String,
    /// The key of the collection's definition. None for a definition.
    definition_key: Option<String>,
    /// How long a writer of the collection counts, in seconds.
    timeout: i64,
    since: Instant,
}

impl Purge {
    pub(crate) fn new(
        cache: Arc<Cache>,
        document_key: &str,
        collection_key: &str,
        definition_key: Option<&str>,
        timeout: i64,
    ) -> Self {
        Self {
            cache,
            subject: Subject::Document(document_key.to_owned()),
            collection_key: collection_key.to_owned(),
            definition_key: definition_key.map(str::to_owned),
            timeout,
            since: Instant::now(),
        }
    }

    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cache, &other.cache)
            && self.subject == other.subject
            && self.collection_key == other.collection_key
    }

    async fn run(&self) -> Result<()> {
        match &self.subject {
            Subject::Document(key) => {
                self.cache.purge(key, "").await?;
            }
            Subject::Collection(definition_key) => {
                let mutation = Mutation::new(self.cache.clone());
                let token = create_document_cache_token();
                mutation.begin(&self.collection_key, &token, self.timeout).await?;
                let retired = self.cache.purge(definition_key, "").await;
                mutation.finish(&self.collection_key, &token, self.timeout).await?;
                retired?;
                self.cache.purge(definition_key, "").await?;
            }
        }
        Ok(())
    }
}

/// How many purges, waiting or being made, clear each key, in lower case as the cache keeps it.
type Keys = HashMap<String, usize>;

struct Repeats {
    /// The one being made is not among them, so that a later write's own purge joins them.
    waiting: VecDeque<Purge>,
    documents: Keys,
    collections: Keys,
    /// Whether the task that makes them runs.
    running: bool,
}

static REPEATS: LazyLock<Mutex<Repeats>> = LazyLock::new(|| {
    Mutex::new(Repeats { waiting: VecDeque::new(), documents: Keys::new(), collections: Keys::new(), running: false })
});

/// Whether any purge waits, for a read to tell without the lock.
static WAITING: AtomicBool = AtomicBool::new(false);

fn repeats() -> MutexGuard<'static, Repeats> {
    REPEATS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Repeats {
    fn keys(&mut self, purge: &Purge) -> (&mut Keys, String) {
        match &purge.subject {
            Subject::Document(key) => (&mut self.documents, key.to_lowercase()),
            Subject::Collection(_) => (&mut self.collections, purge.collection_key.to_lowercase()),
        }
    }

    fn add(&mut self, mut purge: Purge) {
        if (self.documents.len() >= DOCUMENTS || purge.since.elapsed() >= PATIENCE)
            && let Some(definition_key) = purge.definition_key.take()
        {
            purge.subject = Subject::Collection(definition_key);
        }
        let (keys, key) = self.keys(&purge);
        let known = keys.contains_key(&key);
        if known && self.waiting.iter().any(|waiting| waiting.same(&purge)) {
            return;
        }
        let (keys, key) = self.keys(&purge);
        *keys.entry(key).or_default() += 1;
        self.waiting.push_back(purge);
    }

    /// Takes a purge that was made, or is added again, off the keys.
    fn remove(&mut self, purge: &Purge) {
        let (keys, key) = self.keys(purge);
        if let Entry::Occupied(mut count) = keys.entry(key) {
            *count.get_mut() -= 1;
            if *count.get() == 0 {
                count.remove();
            }
        }
    }

    /// Whether a purge clears `key`, in lower case: its own, or that of the collection it starts with.
    fn clears(&self, key: &str) -> bool {
        self.documents.contains_key(key)
            || key.match_indices(':').any(|(end, _)| self.collections.contains_key(&key[..end]))
    }
}

/// Makes `purges` again until the cache confirms each. One task does so for the process, one purge
/// at a time. After a failure the next one is tried a pause later, whichever it is, as a success
/// tells that the cache answers again and the others follow it without a pause. A cache without
/// versions serves no document, so nothing of it waits.
pub(crate) fn repeat(mut purges: Vec<Purge>) {
    purges.retain(|purge| purge.cache.supports_versioning());
    if purges.is_empty() {
        return;
    }
    let mut repeats = repeats();
    WAITING.store(true, Ordering::Release);
    for purge in purges {
        repeats.add(purge);
    }
    start(repeats);
}

/// Starts the task unless it runs. A runtime that is ending drops it at once, which takes the lock
/// again, so the lock is let go first.
fn start(mut repeats: MutexGuard<'static, Repeats>) {
    let runs = std::mem::replace(&mut repeats.running, true);
    drop(repeats);
    if !runs {
        utopia_async::spawn(run(Running(None)));
    }
}

/// Whether the document cached under `document_key` still waits for its purge, so that a read of
/// this process takes it from the database. Starts the task again if it was dropped.
pub(crate) fn waits(document_key: &str) -> bool {
    if !WAITING.load(Ordering::Acquire) {
        return false;
    }
    let key = document_key.to_lowercase();
    let repeats = repeats();
    let waits = repeats.clears(&key);
    if waits {
        start(repeats);
    }
    waits
}

async fn run(mut running: Running) {
    let mut pause = PAUSE;
    let mut made = 0_usize;
    loop {
        utopia_async::sleep(pause).await;
        let next = {
            let mut repeats = repeats();
            let next = repeats.waiting.pop_front();
            repeats.running = next.is_some();
            WAITING.store(next.is_some(), Ordering::Release);
            next
        };
        let Some(purge) = next else {
            std::mem::forget(running);
            warning(format!("Cache purges made again after a commit: {made}"));
            return;
        };
        let purge = running.0.insert(purge);
        let result = purge.run().await;
        let Some(purge) = running.0.take() else { continue };
        let mut repeats = repeats();
        repeats.remove(&purge);
        if result.is_ok() {
            made += 1;
            pause = Duration::ZERO;
        } else {
            pause = PAUSE;
            repeats.add(purge);
        }
    }
}

/// The purge being made. Dropped before its end, the task leaves it waiting for the next repeat or
/// read to start the task again.
struct Running(Option<Purge>);

impl Drop for Running {
    fn drop(&mut self) {
        let mut repeats = repeats();
        repeats.running = false;
        if let Some(purge) = self.0.take() {
            repeats.remove(&purge);
            repeats.add(purge);
        }
        warning(format!("Cache purges after a commit stopped, still waiting: {}", repeats.waiting.len()));
    }
}
