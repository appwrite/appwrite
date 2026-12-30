//! The errors queue's worker: groups error events into issues and writes them to ClickHouse.
//!
//! It reads the queue from NATS JetStream or Redis, wherever the API publishes it. Each message is
//! one event (`appwrite_errors::event::Message`). Noise (bots, extensions, benign browser warnings)
//! is dropped. Every other event has its JavaScript frames mapped through its release's source
//! maps, is fingerprinted, its issue and release found or created in the project's database, and
//! its row written to `errors_events` in one insert per batch, at most LINGER after the batch's
//! first message. A message is acknowledged once ClickHouse has stored it and its issue is
//! updated, so a killed worker loses nothing; the issue and release lookups are idempotent and a
//! stored event is not written again, so a retry makes no second issue or row.
//!
//! An insert that fails is retried on the queue's backoff, unless ClickHouse refused the rows
//! themselves: then each message is written on its own, so only the one that holds the bad row
//! fails, and it is dead-lettered. After the insert, each touched issue gets its counts from the
//! hourly rollup at most once a minute, and a resolved issue reopens when a newer build fails.
//!
//! With `_APP_ERRORS=disabled` the worker reads nothing and waits to be stopped.

mod config;
mod db;
mod insert;
mod issues;
mod releases;
mod storage;
mod symbolicate;

use std::collections::{HashMap, HashSet};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use appwrite_errors::event::{self, Message};
use appwrite_errors::filters;
use appwrite_errors::fingerprint::{self, Fingerprint};
use appwrite_errors::sourcemaps;
use utopia_cache::{AnyCodec, Cache, Compat, None as NoCache, Redis as RedisCache};
use utopia_clickhouse::{Client as ClickHouse, Error as ClickHouseError};
use utopia_database::Database;
use utopia_queue::{Batch, Batches, Delivery, Flushed, Worker};
use utopia_span::{Failure, Span, Stdout};

use crate::config::Config;
use crate::db::Databases;
use crate::issues::{Issues, Seen};
use crate::releases::Releases;
use crate::symbolicate::Maps;

/// How long a batch waits for more messages after its first.
const LINGER: Duration = Duration::from_millis(500);
/// A batch of this many messages is written without waiting out its linger.
const MOST_MESSAGES: usize = 1_000;
/// Nor one with this many bytes of messages: an event can be 256 KiB.
const MOST_BYTES: usize = 16 << 20;
/// The span of an insert, as `app/worker.php` names the PHP workers'.
const ACTION: &str = "worker.errors";
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            Span::new("process.start").finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");
    let meters = match appwrite_worker::meters(&config.worker, "errors") {
        Ok(meters) => meters,
        Err(error) => {
            start.finish_with(None, Some(error));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            start.finish_with(None, Some(Failure::from_error(&error)));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let code = runtime.block_on(async {
        let stop = match utopia_queue::shutdown() {
            Ok(stop) => stop,
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };
        if !config.enabled() {
            // Exiting would only have the container restarted.
            start.set("errors.enabled", false);
            start.finish();
            stop.await;
            span(&config, "process.stop").finish();
            return ExitCode::SUCCESS;
        }
        match connect(&config).await {
            Ok((clickhouse, databases, worker)) => {
                start.finish();
                run(&config, &clickhouse, &databases, &worker, stop).await;
                span(&config, "process.stop").finish();
                ExitCode::SUCCESS
            }
            Err(error) => {
                start.finish_with(None, Some(error));
                ExitCode::FAILURE
            }
        }
    });
    drop(runtime);
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    Span::flush(SENTRY_FLUSH);
    code
}

/// A span with what every span of this worker carries.
fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue.name.as_str(), action)
}

async fn connect(config: &Config) -> Result<(ClickHouse, Databases, Worker), Failure> {
    let failure = |message: String| Failure::new("process.start", message);
    let clickhouse = ClickHouse::from_dsn(config.clickhouse.dsn.expose())
        .map_err(|error| Failure::from_error(&error))?
        // Written at once rather than through ClickHouse's insert buffer: the batch already is the buffer.
        .with_setting("async_insert", "0")
        .with_deduplicate();
    let cache = match config.cache_dsn() {
        Some(dsn) => {
            let connection = redis::Client::open(dsn.as_str())
                .map_err(|e| failure(format!("cache open: {e}")))?
                .get_connection_manager()
                .await
                .map_err(|e| failure(format!("cache connect: {e}")))?;
            let writer = AnyCodec::named(config.redis.cache_codec.as_deref().unwrap_or_default()).map_err(failure)?;
            let cache = Cache::from_dyn(Arc::new(RedisCache::with_codec(connection, Compat::new(writer))));
            let namespace = config.cache_namespace();
            Arc::new(if namespace.is_empty() { cache } else { cache.with_namespace(&namespace) })
        }
        None => Arc::new(Cache::from_dyn(Arc::new(NoCache))),
    };
    let databases = Databases::connect(config, cache).await.map_err(failure)?;
    let worker =
        Worker::connect(&config.queue_dsn(), &config.queue.name).await.map_err(|error| Failure::from_error(&error))?;
    Ok((clickhouse, databases, worker))
}

/// Where a project's issues and releases are kept.
trait Store {
    /// The project's database, or `None` once the project is gone.
    async fn database(&self, project: &event::Project) -> Result<Option<Database>, String>;
}

impl Store for Databases {
    async fn database(&self, project: &event::Project) -> Result<Option<Database>, String> {
        match self.project(&project.id, &project.sequence).await? {
            Some(project) => self.of(&project).map(Some),
            None => Ok(None),
        }
    }
}

/// What the worker keeps between batches.
struct State<'a, S> {
    config: &'a Config,
    clickhouse: &'a ClickHouse,
    store: &'a S,
    issues: Issues,
    releases: Releases,
    maps: Maps,
}

/// Works the queue until `stop`.
async fn run(config: &Config, clickhouse: &ClickHouse, store: &impl Store, worker: &Worker, stop: impl Future) {
    let maps = Maps::new(config.storage.clone(), storage::ERRORS);
    let state = State { config, clickhouse, store, issues: Issues::default(), releases: Releases::default(), maps };
    worker
        .run_batch(
            Batches { linger: LINGER, size: MOST_MESSAGES },
            stop,
            |error| span(config, ACTION).finish_with(None, Some(Failure::from_error(&error))),
            || Events { state: &state, held: Vec::new(), bytes: 0, attempt: 1 },
        )
        .await;
}

/// A message `add` took in, by its position.
enum Held {
    Event(Box<(Message, Fingerprint)>),
    Noise,
}

/// One insert's worth of events, in the order they were added.
struct Events<'a, S> {
    state: &'a State<'a, S>,
    held: Vec<Held>,
    bytes: usize,
    /// The latest delivery among its messages.
    attempt: i64,
}

impl<S: Store> Batch for Events<'_, S> {
    /// Takes in a message's event. One that holds no event is dead-lettered; noise is acknowledged.
    fn add(&mut self, delivery: &Delivery) -> Result<(), utopia_queue::Failure> {
        let payload = &delivery.envelope.payload;
        let message = serde_json::from_value::<Message>(payload.clone())
            .map_err(|error| error.to_string())
            .and_then(|message| match message {
                _ if message.project.id.is_empty() || message.project.sequence.is_empty() => {
                    Err("The message names no project.".to_owned())
                }
                _ if event::event_id(&message.event.event_id).as_deref() != Some(message.event.event_id.as_str()) => {
                    Err("The event has no valid ID.".to_owned())
                }
                message => Ok(message),
            })
            .map_err(|error| {
                let refused = span(self.state.config, ACTION);
                refused.set("message.id", delivery.envelope.pid.as_str()).set("message.attempt", attempt(delivery));
                if let Some(project) = payload["project"]["$id"].as_str() {
                    refused.set("project.id", project);
                }
                refused.finish_with(None, Some(Failure::new("Exception", error)));
                utopia_queue::Failure::Permanent
            })?;
        self.attempt = self.attempt.max(attempt(delivery));
        if filters::noise(&message.event, &message.client.user_agent).is_some() {
            self.held.push(Held::Noise);
            return Ok(());
        }
        self.bytes += payload.to_string().len();
        let fingerprint = fingerprint::resolve(&message.event);
        self.held.push(Held::Event(Box::new((message, fingerprint))));
        Ok(())
    }

    fn full(&self) -> bool {
        self.bytes >= MOST_BYTES
    }

    /// Writes every row in one insert; refused rows are retried one message each, so only the bad one fails.
    async fn flush(mut self) -> Flushed {
        let state = self.state;
        let mut failed = Vec::new();
        let mut databases: HashMap<String, Option<Database>> = HashMap::new();
        let mut chunks: Vec<(usize, Vec<u8>)> = Vec::new();
        let mut seen: HashMap<usize, ((String, String), Seen)> = HashMap::new();
        let mut retried: HashSet<usize> = HashSet::new();
        for (index, held) in self.held.iter_mut().enumerate() {
            let Held::Event(item) = held else { continue };
            let (message, fingerprint) = item.as_mut();
            if !sourcemaps::wants(&message.event) {
                continue;
            }
            if !databases.contains_key(&message.project.id) {
                // A database that cannot be reached fails the message below.
                let Ok(database) = state.store.database(&message.project).await else { continue };
                databases.insert(message.project.id.clone(), database);
            }
            let Some(Some(db)) = databases.get(&message.project.id) else { continue };
            match state.maps.symbolicate(db, message).await {
                Ok(true) => *fingerprint = fingerprint::resolve(&message.event),
                Ok(false) => {}
                // Grouped on its minified frames, the event would open an issue of its own.
                Err(error) => {
                    failed.push((index, refuse(state.config, message, error, utopia_queue::Failure::Retry)));
                    retried.insert(index);
                }
            }
        }
        let noise = self.held.iter().filter(|held| matches!(held, Held::Noise)).count();
        let mut ids: HashMap<&str, Vec<&str>> = HashMap::new();
        for held in &self.held {
            if let Held::Event(item) = held {
                ids.entry(item.0.project.sequence.as_str()).or_default().push(item.0.event.event_id.as_str());
            }
        }
        let mut stored: HashMap<&str, Result<HashSet<String>, String>> = HashMap::new();
        let mut written: HashSet<(&str, &str)> = HashSet::new();
        let mut duplicates = 0_i64;

        for (index, held) in self.held.iter().enumerate() {
            let Held::Event(item) = held else { continue };
            if retried.contains(&index) {
                continue;
            }
            let (message, fingerprint) = item.as_ref();
            let project = &message.project;
            if !databases.contains_key(&project.id) {
                match state.store.database(project).await {
                    Ok(database) => {
                        databases.insert(project.id.clone(), database);
                    }
                    Err(error) => {
                        failed.push((index, refuse(state.config, message, error, utopia_queue::Failure::Retry)));
                        continue;
                    }
                }
            }
            // The project is gone, and its events with it.
            let Some(Some(db)) = databases.get(&project.id) else { continue };
            let sequence = project.sequence.as_str();
            if !stored.contains_key(sequence) {
                let found = insert::stored(state.clickhouse, sequence, &ids[sequence]).await;
                stored.insert(sequence, found);
            }
            // A stored event is not written again, but its issue is: a retry finishes an update that failed.
            let duplicate = match &stored[sequence] {
                Err(error) => {
                    failed.push((index, refuse(state.config, message, error.clone(), utopia_queue::Failure::Retry)));
                    continue;
                }
                Ok(found) => found.contains(&message.event.event_id),
            };
            if !written.insert((sequence, message.event.event_id.as_str())) {
                duplicates += 1;
                continue;
            }
            let resolved = async {
                let release = state.releases.resolve(db, &project.sequence, &message.event).await?;
                let issue = state.issues.resolve(db, message, fingerprint, &release).await?;
                Ok::<_, utopia_database::Error>((release, issue))
            };
            match resolved.await {
                Ok((release, issue)) => {
                    if duplicate {
                        duplicates += 1;
                    } else {
                        let row = insert::row(message, &issue, fingerprint, &release, state.config.retention);
                        let mut chunk = row.to_string().into_bytes();
                        chunk.push(b'\n');
                        chunks.push((index, chunk));
                    }
                    let event = &message.event;
                    let touched = Seen { issue, release: event.release.clone(), environment: release.environment };
                    seen.insert(index, ((project.id.clone(), project.sequence.clone()), touched));
                }
                Err(error) => {
                    failed
                        .push((index, refuse(state.config, message, error.to_string(), utopia_queue::Failure::Retry)));
                }
            }
        }

        if !chunks.is_empty() {
            let insert = span(state.config, ACTION);
            insert
                .set("message.count", self.held.len() as i64)
                .set("events.count", chunks.len() as i64)
                .set("events.filtered", noise as i64)
                .set("events.duplicate", duplicates)
                .set("message.attempt", self.attempt);
            let body: Vec<u8> = chunks.iter().flat_map(|(_, chunk)| chunk.iter().copied()).collect();
            let result = state.clickhouse.insert_json_each_row(insert::TABLE, body).await;
            insert.finish_with(None, result.as_ref().err().map(span_failure));
            match result {
                Ok(()) => {}
                // A batch of one already is its message on its own.
                Err(error) if !refused(&error) || chunks.len() == 1 => {
                    for (index, _) in &chunks {
                        seen.remove(index);
                        failed.push((*index, outcome(&error)));
                    }
                }
                Err(_) => {
                    for (index, chunk) in chunks {
                        let alone = span(state.config, ACTION);
                        alone.set("message.count", 1).set("message.attempt", self.attempt);
                        let result = state.clickhouse.insert_json_each_row(insert::TABLE, chunk).await;
                        alone.finish_with(None, result.as_ref().err().map(span_failure));
                        if let Err(error) = result {
                            seen.remove(&index);
                            failed.push((index, outcome(&error)));
                        }
                    }
                }
            }
        }

        let mut stored: Vec<_> = seen.into_iter().collect();
        stored.sort_by_key(|(index, _)| *index);
        let mut by_project: HashMap<(String, String), (Vec<usize>, Vec<Seen>)> = HashMap::new();
        for (index, (project, touched)) in stored {
            let entry = by_project.entry(project).or_default();
            entry.0.push(index);
            entry.1.push(touched);
        }
        for ((id, sequence), (indexes, touched)) in by_project {
            let Some(Some(db)) = databases.get(&id) else { continue };
            if let Err(error) = state.issues.update(db, state.clickhouse, &sequence, &touched).await {
                let update = span(state.config, ACTION);
                update.set("project.id", id.as_str());
                update.finish_with(None, Some(Failure::new("Exception", error)));
                failed.extend(indexes.into_iter().map(|index| (index, utopia_queue::Failure::Retry)));
            }
        }
        Ok(failed)
    }
}

/// Reports why the event was not stored, and returns `failure`.
fn refuse(config: &Config, message: &Message, error: String, failure: utopia_queue::Failure) -> utopia_queue::Failure {
    let refused = span(config, ACTION);
    refused.set("project.id", message.project.id.as_str()).set("event.id", message.event.event_id.as_str());
    refused.finish_with(None, Some(Failure::new("Exception", error)));
    failure
}

/// Which delivery of the message this is, from 1.
fn attempt(delivery: &Delivery) -> i64 {
    delivery.attempts as i64 + 1
}

/// ClickHouse refused the rows themselves (HTTP 400 or a query build failure): the same rows fail
/// however often they are sent.
fn refused(error: &ClickHouseError) -> bool {
    error.is_bad_request() || matches!(error, ClickHouseError::Query(_))
}

fn span_failure(error: &ClickHouseError) -> Failure {
    Failure::new(error.kind(), error.to_string())
}

/// Refused rows are dead-lettered, since no retry changes them. Anything else is retried.
fn outcome(error: &ClickHouseError) -> utopia_queue::Failure {
    if refused(error) { utopia_queue::Failure::Permanent } else { utopia_queue::Failure::Retry }
}

#[cfg(test)]
mod tests;
