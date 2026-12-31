//! `Appwrite\Vcs\Locks`: locks on work with a Git provider that only one process may do at a time.
//! PHP takes the same ones, so a change here goes there too.
use std::time::Duration;

use appwrite_core::database::documents::sequence_text;
use utopia_database::database::BATCH_SIZE;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Kind, Query, Result};

/// Seconds after which a lock that was not released is taken over.
pub const ABANDONED_AFTER: i64 = 180;

/// Attempts to take a lock, a second apart.
const ATTEMPTS: usize = 9;

const COLLECTION: &str = "vcsCommentLocks";

/// A lock this process holds, until it releases it or is taken over.
#[derive(Debug)]
pub struct Lock {
    /// Proves who holds it: the lock of the holder after a takeover has another.
    sequence: String,
}

impl Lock {
    /// Takes the lock, or takes over one left behind. An error when another holder outlasts the wait.
    pub async fn acquire(platform: &Database, id: &str) -> Result<Self> {
        let mut attempt = 1;
        loop {
            match platform.authorization().skip(Self::take(platform, id)).await {
                Ok(lock) => return Ok(lock),
                Err(error) if attempt == ATTEMPTS => return Err(error),
                Err(_) => utopia_async::sleep(Duration::from_secs(1)).await,
            }
            attempt += 1;
        }
    }

    /// Recheck ownership after fetching and rendering the comment.
    pub async fn is_held(&self, platform: &Database, id: &str) -> Result<bool> {
        let read = platform.with_transaction(|| platform.get_document(COLLECTION, id, Vec::new(), true));
        let current = platform.authorization().skip(read).await?;
        Ok(!current.is_empty() && sequence_text(&current) == self.sequence)
    }

    /// Gives back a lock that is still this holder's own. A failure leaves it to be taken over.
    pub async fn release(self, platform: &Database) {
        if let Err(error) = platform.authorization().skip(remove(platform, &self.sequence)).await {
            tracing::warn!(%error, "a lock was not released");
        }
    }

    async fn take(platform: &Database, id: &str) -> Result<Self> {
        let error = match Self::create(platform, id).await {
            Err(error) if error.is_a(Kind::Duplicate) => error,
            taken => return taken,
        };
        let current = platform.find_one(COLLECTION, vec![Query::equal("$id", [id])]).await?;
        if !is_abandoned(&current) {
            return Err(error);
        }
        // Only the row read above is removed, so of several takers one creates the next.
        remove(platform, &sequence_text(&current)).await?;
        Self::create(platform, id).await
    }

    async fn create(platform: &Database, id: &str) -> Result<Self> {
        let lock = platform.create_document(COLLECTION, Document::from_pairs([("$id", id.into())])?).await?;
        Ok(Self { sequence: sequence_text(&lock) })
    }
}

fn is_abandoned(lock: &Document) -> bool {
    Timestamp::of(lock.get("$createdAt"))
        .is_some_and(|created| created < Timestamp::now().add_seconds(-ABANDONED_AFTER))
}

async fn remove(platform: &Database, sequence: &str) -> Result<()> {
    let own = vec![Query::equal("$sequence", [sequence])];
    platform.delete_documents(COLLECTION, own, BATCH_SIZE, None).await.map(drop)
}
