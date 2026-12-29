//! CE's listeners (PHP: `src/Appwrite/Bus/Listeners`), one file each.

mod errors;
mod execution_cancelled_cleanup;
mod log;
mod mails;
mod usage;

pub use errors::Errors;
pub use execution_cancelled_cleanup::ExecutionCancelledCleanup;
pub use log::Log;
pub use mails::Mails;
pub use usage::Usage;

use serde_json::Value;

use crate::platform::State;
use crate::{Error, Result};

/// Publishes a listener's job. The error keeps the reason, which only the log shows.
async fn publish(state: &State, queue: &str, message: Value) -> Result<()> {
    state.publisher.publish_value(queue, message).await.map_err(|error| {
        tracing::warn!(%error, queue, "queue publish failed");
        Error::internal(error.to_string())
    })
}
