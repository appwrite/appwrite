//! List admission, timeout attribution and query hooks for database actions.
use super::ActionContext;
use crate::platform::ListedQuery;
use crate::telemetry::ListTimeoutStage;
use crate::unported::{self, Reason};

impl ActionContext<'_> {
    pub fn fallback_serves(&self) -> bool {
        crate::fallback::serves(&self.0.state, &self.0.request)
    }

    pub fn refuse_with_pool_state(&mut self, reason: impl Reason, calm: bool) -> crate::Error {
        unported::refuse_with_pool_state(self.0, reason, Some(calm))
    }

    pub fn tag_list_timeout(&mut self, stage: ListTimeoutStage) {
        if self.0.state.http.list_timeouts_enabled() {
            self.0.extensions.insert(stage);
        }
    }

    pub fn route_path(&self) -> &'static str {
        self.0.route.path()
    }

    pub fn count_unported(&self, reason: impl Reason) {
        unported::count(&self.0.state, reason, self.route_path());
    }

    pub fn list_cache_status(&mut self, header: &'static str, hit: bool) {
        self.0.response_headers.push((header, if hit { "hit" } else { "miss" }.to_owned()));
    }

    pub fn after_query(&self, listed: &ListedQuery<'_>) {
        self.0.state.hooks.after_query(self.0, listed);
    }
}
