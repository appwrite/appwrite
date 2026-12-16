//! Temporary Cloud rollout check for live single creates. Keep the sample
//! bounded even when clients stop reading or the writer is saturated.

use std::time::Duration;

use appwrite_core::platform::Context;
use utopia_async::sync::{Semaphore, SemaphorePermit};
use utopia_database::database::readback::{Created, Verdict};
use utopia_http::Response;

static SLOTS: Semaphore = Semaphore::const_new(4);

pub(crate) fn sample(context: &Context) -> Option<SemaphorePermit<'static>> {
    if context.state.config.edition != "cloud"
        || context.state.is_shadow()
        || appwrite_core::shadow::dry_run().is_some()
    {
        return None;
    }
    if !matches!(context.route.name, "createDocument" | "createRow") || !context.state.config.sample_create_readback() {
        return None;
    }
    SLOTS.try_acquire().ok()
}

pub(crate) fn schedule(context: &Context, response: &mut Response, sample: (SemaphorePermit<'static>, Created)) {
    let route = context.route.name;
    let counter = context.state.create_readbacks.clone();
    response.after_send(async move {
        let (_permit, created) = sample;
        let Ok(Ok(verdict)) = utopia_async::timeout(Duration::from_secs(2), created.verify()).await else {
            // An unavailable writer is not evidence that the row is absent.
            return;
        };
        let word = match verdict {
            Verdict::Match => "match",
            Verdict::Mismatch => "mismatch",
            Verdict::Changed => "changed",
            Verdict::Missing => "missing",
        };
        counter.add(1, &[("word", word.into())]);
        tracing::info!(parent: None, route, word, "database create readback");
    });
}
