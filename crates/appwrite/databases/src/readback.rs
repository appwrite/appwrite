//! Temporary Cloud rollout check for live single creates and updates. Count at the
//! commit boundary, even if the request never reaches a successful flush.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::platform::Context;
use utopia_async::sync::{Semaphore, SemaphorePermit};
use utopia_database::database::readback::{Snapshot, Verdict};
use utopia_http::Response;
use utopia_telemetry::Counter;

static SLOTS: Semaphore = Semaphore::const_new(4);

type Slot = SemaphorePermit<'static>;

pub(crate) fn sample(context: &Context) -> Result<Slot, &'static str> {
    if context.state.config.edition != "cloud"
        || context.state.is_shadow()
        || appwrite_core::shadow::dry_run().is_some()
        || !context.state.config.sample_create_readback()
    {
        return Err("sampling");
    }
    SLOTS.try_acquire().map_err(|_| "capacity")
}

/// Only the live receipt observer can arm this guard. If the request is
/// cancelled during post-commit cleanup the observer drops its copy too.
#[derive(Clone, Default)]
pub(crate) struct Commit(Arc<Mutex<Option<Outcome>>>);

impl Commit {
    pub(crate) fn observer(&self, context: &Context) -> impl Fn() + Send + Sync + 'static {
        let pending = self.clone();
        let route = context.route.name;
        let eligible = context.state.eligible_creates.clone();
        let counter = context.state.create_readbacks.clone();
        move || {
            eligible.add(1, &[("operation", route.into())]);
            *pending.0.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(Outcome { route, counter: counter.clone(), skip: Some("response") });
        }
    }

    pub(crate) fn schedule(
        self,
        response: &mut Response,
        slot: Result<Slot, &'static str>,
        snapshot: Option<Snapshot>,
    ) {
        let Some(mut outcome) = self.0.lock().unwrap_or_else(|e| e.into_inner()).take() else {
            return;
        };
        let permit = match slot {
            Ok(permit) => permit,
            Err(reason) => {
                outcome.skip = Some(reason);
                return;
            }
        };
        let Some(snapshot) = snapshot else {
            outcome.skip = Some("snapshot");
            return;
        };
        outcome.skip = Some("send");
        response.after_send(async move {
            let _permit = permit;
            outcome.skip = Some("cancelled");
            let word = match utopia_async::timeout(Duration::from_secs(2), snapshot.verify()).await {
                Ok(Ok(Verdict::Match)) => "match",
                Ok(Ok(Verdict::Mismatch)) => "mismatch",
                Ok(Ok(Verdict::Changed)) => "changed",
                Ok(Ok(Verdict::Missing)) => "missing",
                Ok(Err(_)) | Err(_) => "error",
            };
            outcome.skip = None;
            outcome.record(word, "none");
        });
    }
}

/// One owner from commit through flush and detached verification. A dropped
/// response, aborted task or early return must still close the accounting.
struct Outcome {
    route: &'static str,
    counter: Counter,
    skip: Option<&'static str>,
}

impl Outcome {
    fn record(&self, word: &'static str, reason: &'static str) {
        self.counter.add(1, &[("operation", self.route.into()), ("word", word.into()), ("reason", reason.into())]);
        if matches!(self.route, "updateDocument" | "updateRow") {
            tracing::info!(parent: None, route = self.route, word, reason, "database update readback");
        } else {
            tracing::info!(parent: None, route = self.route, word, reason, "database create readback");
        }
    }
}

impl Drop for Outcome {
    fn drop(&mut self) {
        if let Some(reason) = self.skip {
            self.record("skipped", reason);
        }
    }
}
