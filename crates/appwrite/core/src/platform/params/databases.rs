//! List and write services for database actions.
use crate::database::documents::Attributes;
use php_std::datetime::{DateTime, TzInfo};

use super::ActionContext;
use crate::platform::{ListedQuery, TimedOutQuery};
use crate::telemetry::ListTimeoutStage;
use crate::unported::{self, Reason};
use crate::{Error, ErrorType, Result};

impl ActionContext<'_> {
    /// The `requestTimestamp` resource: `X-Appwrite-Timestamp` as `new \DateTime($header)`, `None`
    /// where PHP's `empty()` skips the header.
    pub fn request_timestamp(&self) -> Result<Option<DateTime>> {
        let header = self.0.request.header_or_empty("x-appwrite-timestamp");
        if header.is_empty() || header == "0" {
            return Ok(None);
        }
        DateTime::new(header.as_bytes(), None, &TzInfo::utc()).map(Some).map_err(|_| {
            Error::with_message(ErrorType::GeneralArgumentInvalid, "Invalid X-Appwrite-Timestamp header value")
        })
    }

    pub async fn publish_realtime(&self, message: &[u8]) -> utopia_cache::redis::RedisResult<()> {
        self.0.state.publish("realtime", message).await
    }

    /// `$queueForEvents->setContext('database', $database)`.
    pub fn event_database(&mut self, database: &utopia_database::Document) {
        let context = self.0.events.database.get_or_insert_default();
        context.id = database.id().to_owned();
        context.kind = database.string_or_empty("type");
    }

    /// `Event::generateEvents($queueForEvents->getEvent(), $queueForEvents->getParams())`.
    pub fn event_names(&self) -> Result<Vec<String>> {
        let events = &self.0.events;
        let pattern = events.event.as_deref().or(self.0.route.event()).unwrap_or_default();
        crate::event::generate_events(pattern, &events.params).map_err(Error::internal)
    }

    /// The databases worker's queue for the project (`Publisher\Database::getQueueFromProject()`):
    /// the host of the project's database, or the default queue for a project without one.
    pub fn databases_queue(&self) -> Result<String> {
        let database = &self.0.project.database;
        // PHP's `empty()`.
        if database.is_empty() || database == "0" {
            return Ok(self.0.state.config.queue_databases.clone());
        }
        let dsn = utopia_dsn::Dsn::parse(database)
            .or_else(|_| utopia_dsn::Dsn::parse(&format!("mysql://{database}")))
            .map_err(|e| Error::internal(format!("Invalid project database DSN: {e}")))?;
        Ok(dsn.host().to_owned())
    }

    pub fn fallback_serves(&self) -> bool {
        crate::fallback::serves(&self.0.state, &self.0.request)
    }

    pub fn refuse_with_pool_state(&mut self, reason: impl Reason, calm: bool) -> Error {
        unported::refuse_with_pool_state(self.0, reason, Some(calm))
    }

    pub fn tag_list_timeout(&mut self, stage: ListTimeoutStage) {
        if self.0.state.http.list_timeouts_enabled() {
            self.0.extensions.insert(stage);
        }
    }

    /// The work a stopping process finishes ([`crate::jobs`]).
    pub fn jobs(&self) -> &crate::jobs::Jobs {
        &self.0.state.jobs
    }

    /// `databases.transactions.commits`.
    pub fn transaction_commits(&self) -> &crate::telemetry::TransactionCommits {
        &self.0.state.transaction_commits
    }

    pub fn route_path(&self) -> &'static str {
        self.0.route.path()
    }

    pub fn count_unported(&self, reason: impl Reason) {
        unported::count(&self.0.state, reason, self.route_path());
    }

    /// Counts a list of a slow table by what became of its turn (`document.list.turns`).
    pub fn count_list_turn(&self, outcome: &'static str) {
        self.0.state.telemetry.counter("document.list.turns", Some("{request}"), None).add(
            1,
            &[
                ("http.route", utopia_telemetry::Value::from(self.route_path())),
                ("outcome", utopia_telemetry::Value::from(outcome)),
            ],
        );
    }

    pub fn list_cache_status(&mut self, header: &'static str, hit: bool) {
        self.0.response_headers.push((header, if hit { "hit" } else { "miss" }.to_owned()));
    }

    /// `Http::isDevelopment()`.
    pub fn is_development(&self) -> bool {
        self.0.state.config.development
    }

    pub fn after_query(&self, listed: &ListedQuery<'_>) {
        self.0.state.hooks.after_query(self.0, listed);
    }

    pub fn query_timeout(&self, timed_out: &TimedOutQuery<'_>) {
        self.0.state.hooks.query_timeout(self.0, timed_out);
    }
}

/// Services used by write receipts and sampled readbacks. Neither observer needs request input.
pub struct WriteObservation<'a> {
    pub config: &'a crate::config::Config,
    pub project: &'a crate::database::Project,
    pub operation: &'static str,
    pub shadow: bool,
    pub telemetry: &'a dyn utopia_telemetry::Telemetry,
    pub eligible_creates: &'a utopia_telemetry::Counter,
    pub create_readbacks: &'a utopia_telemetry::Counter,
    pub readback_readers: &'a std::sync::Arc<utopia_async::sync::Semaphore>,
}

pub trait ObserveWrite {
    fn write_observation(&self) -> WriteObservation<'_>;
}

impl ObserveWrite for super::Context {
    fn write_observation(&self) -> WriteObservation<'_> {
        WriteObservation {
            config: &self.state.config,
            project: &self.project,
            operation: self.route.name(),
            shadow: self.state.is_shadow(),
            telemetry: self.state.telemetry.as_ref(),
            eligible_creates: &self.state.eligible_creates,
            create_readbacks: &self.state.create_readbacks,
            readback_readers: &self.state.readback_readers,
        }
    }
}

impl ObserveWrite for ActionContext<'_> {
    fn write_observation(&self) -> WriteObservation<'_> {
        self.0.write_observation()
    }
}
