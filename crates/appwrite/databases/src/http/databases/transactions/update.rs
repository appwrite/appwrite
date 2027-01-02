//! `PATCH /v1/databases/transactions/:transactionId`:
//! `Modules/Databases/Http/Databases/Transactions/Update.php`, which TablesDB's `updateTransaction`
//! extends ([`update`]).
//!
//! A rollback, a commit of a transaction that staged nothing, and a commit of plain staged single
//! writes, bulk creates, upserts and ID-filtered updates and deletes ([`crate::commit`]) are served here. Any other commit is left to PHP.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use utopia_database::{Document, Value};
use utopia_http::{Method, Response};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, BoxFuture, Labels, Route};
use appwrite_core::telemetry::{CommitState, TransactionCommits};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::Database;

use super::GROUPS;
use crate::http::database_fields::StrictFlag;
use crate::unported::Unported;
use crate::write::WRITE_LIMITS;
use crate::{Api, commit as replay, staging, transaction};

params! { Params {
    transaction_id: param!("transactionId", ProjectUid, "Transaction ID."),
    commit: param!("commit", StrictFlag, "Commit transaction?"),
    rollback: param!("rollback", StrictFlag, "Rollback transaction?"),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/transactions/:transactionId",
    namespace: "databases",
    name: "updateDatabasesTransaction",
    sdk: "updateTransaction",
    scopes: crate::DOCUMENTS_WRITE,
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, dry_run: true, ..crate::LABELS },
    summary: "Update transaction",
    description: "/docs/references/databases/update-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(200, "transaction")],
    request_examples: crate::http::database_fields::transaction_examples(),
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateTransaction" },
    serve: Rust(action),
);

/// `PATCH /v1/databases/transactions/:transactionId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update(context, Api::Collections, &params.transaction_id, params.commit, params.rollback).await
}

/// The pauses in seconds before each further try to store `failed`. The last one does not double:
/// the last try has to start within the 30 seconds a stopping server waits by default.
const FAILED_RETRIES: [u64; 5] = [1, 2, 4, 8, 8];

/// Counts the states of a commit. `None` for a dry run, which commits nothing.
#[derive(Clone)]
struct Commits(Option<TransactionCommits>);

impl Commits {
    fn of(context: &ActionContext<'_>) -> Self {
        let dry = context.is_shadow() || appwrite_core::shadow::dry_run().is_some();
        Self((!dry).then(|| context.transaction_commits().clone()))
    }

    fn add(&self, state: CommitState) {
        if let Some(commits) = &self.0 {
            commits.add(state);
        }
    }

    fn refused(&self, project: &str, error: &Error, cause: Option<&'static str>) {
        if self.0.is_some() {
            tracing::info!(project, error = error.kind.name(), cause, "database commit refused");
        }
    }
}

/// What the claim under the transaction's lock found.
enum Claim {
    /// Not pending when the lock was taken, or not readable.
    Settled,
    /// The operations staged are not the ones the commit planned for.
    Staged,
    /// Now `status`.
    Taken(Document),
}

/// `Transactions\Update::action()`.
pub(crate) fn update<'a>(
    context: &'a mut ActionContext<'_>,
    api: Api,
    id: &'a str,
    commit: bool,
    rollback: bool,
) -> BoxFuture<'a, Result<Response>> {
    Box::pin(update_transaction(context, api, id, commit, rollback))
}

async fn update_transaction(
    context: &mut ActionContext<'_>,
    api: Api,
    id: &str,
    commit: bool,
    rollback: bool,
) -> Result<Response> {
    if !commit && !rollback {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "Either commit or rollback must be true"));
    }
    if commit && rollback {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "Cannot commit and rollback at the same time"));
    }

    let db = context.db()?;
    let trusted = context.is_key() || context.is_privileged();
    let read = db.get_document("transactions", id, Vec::new(), false);
    let found = if trusted { db.authorization().skip(read).await? } else { read.await? };
    if found.is_empty() || transaction::mismatch(api, &found) {
        return Err(Error::with_params(ErrorType::TransactionNotFound, &[id]));
    }
    if !staging::pending(&found) {
        return Err(Error::new(ErrorType::TransactionNotReady));
    }
    if staging::expired(&found)? {
        return Err(Error::new(ErrorType::TransactionExpired));
    }

    // `Context::commit()` marks the request as past PHP's replay: it is called once the claim has
    // written, and not before, so a commit that finds other operations staged under the lock can
    // still be declined to PHP.
    let writing = AtomicBool::new(false);
    let mut replayed = None;
    let commits = Commits::of(context);
    let claimed = if commit {
        // What is staged is read first: nothing is written until the commit is known to be served.
        let logs = transaction::logs(&db, &found).await?;
        let plan = if logs.is_empty() {
            None
        } else {
            match replay::plan(&db, api, &logs).await? {
                Some(plan) => Some(plan),
                None => return Err(context.refuse(replay::refused(&logs))),
            }
        };
        let target = match &plan {
            Some(plan) => match context.databases_db(&plan.database).await? {
                Some(target) if plan.needs_upserts() && target.adapter().upserts().is_none() => {
                    return Err(context.refuse(Unported::UpsertAdapter));
                }
                Some(target) => Some(target),
                None => return Err(context.refuse(Unported::DedicatedDatabase)),
            },
            None => None,
        };
        let outcome = claim(&db, trusted, id, "committing", Some(logs.len()), &writing).await;
        if writing.load(Ordering::SeqCst) {
            context.commit();
        }
        match outcome? {
            Claim::Taken(_) => commits.add(CommitState::Claimed),
            Claim::Settled => return Err(Error::new(ErrorType::TransactionNotReady)),
            // Staging took the lock first: nothing was written, so PHP replays what it staged.
            Claim::Staged => return Err(context.refuse(Unported::Transaction)),
        }
        if let (Some(plan), Some(target)) = (plan, target) {
            {
                let operation = plan.readback();
                // A commit without a row to check takes no permit.
                let slot = if operation.is_some() { crate::readback::sample(context) } else { Err("bulk") };
                let checked = operation.filter(|_| slot.is_ok());
                let deadline = context.commit_deadline();
                let outcome = replay::replay(&target, &plan, checked, deadline).await;
                match outcome {
                    Ok(mut done) => {
                        // Started before anything else is awaited: the writes stand from here on.
                        let created = operation.and_then(|operation| plan.created(operation));
                        let check = crate::readback::Commit::transaction(context, created, logs.len(), slot.is_ok());
                        check.begin(context.jobs(), slot, done.snapshot.take());
                        replayed = Some((target, plan, done));
                    }
                    Err(failure) => {
                        // A transaction whose commit result is unknown keeps the status `committing`.
                        if failure.unconfirmed() {
                            commits.add(CommitState::Unconfirmed);
                            return Err(replay::refusal(api, failure));
                        }
                        let cause = failure.conflict();
                        let refusal = replay::refusal(api, failure);
                        commits.refused(&context.project().id, &refusal, cause);
                        fail(context, &commits, &db, id).await;
                        return Err(refusal);
                    }
                }
            }
        }
        // Committed, whoever asked. With nothing replayed, a failure settles the claimed transaction as
        // failed, as `Update.php` does; after a replay the writes stand, so the status is retried.
        let mut stored = None;
        for attempt in 1..=3u64 {
            let finished = db.authorization().skip(db.update_document("transactions", id, status("committed"))).await;
            match finished {
                Ok(done) => {
                    commits.add(CommitState::Committed);
                    stored = Some(done);
                    break;
                }
                // The status is stored: only a hook after its commit failed.
                Err(error) if db.failed_after_commit(&error) => {
                    commits.add(CommitState::Committed);
                    break;
                }
                Err(error) if replayed.is_none() => {
                    fail(context, &commits, &db, id).await;
                    return Err(error.into());
                }
                Err(_) if attempt == 3 => {
                    tracing::error!("a transaction committed, but its status could not be stored");
                }
                Err(_) => utopia_async::sleep(Duration::from_millis(100 * attempt)).await,
            }
        }
        let committed = match stored {
            Some(done) if !done.is_empty() => done,
            _ => {
                let mut committed = found;
                committed.put("status", Value::from("committed"));
                committed
            }
        };
        // In the order of `Update.php`: the status, the cleanup, then the events, which read their rows
        // one by one.
        queue_cleanup(context, &committed).await;
        if let Some((target, plan, done)) = replayed {
            let writes = done.writes;
            let events = context.events();
            events.batch = replay::emissions(&target, api, &plan, done).await;
            events.batch_transaction = Some(id.to_owned());
            let sequence = sequence_text(&plan.database);
            context.resource_metric(api.writes_metric(), writes, "database", plan.database.id(), &sequence);
        }
        committed
    } else {
        let outcome = claim(&db, trusted, id, "rolled_back", None, &writing).await;
        if writing.load(Ordering::SeqCst) {
            context.commit();
        }
        let rolled_back = match outcome? {
            Claim::Taken(rolled_back) => rolled_back,
            Claim::Settled | Claim::Staged => return Err(Error::new(ErrorType::TransactionNotReady)),
        };
        queue_cleanup(context, &rolled_back).await;
        rolled_back
    };

    super::render(&claimed)
}

/// `queueCleanup()`: the worker removes what the transaction staged. Its `$sequence` goes as a string.
async fn queue_cleanup(context: &ActionContext<'_>, transaction: &Document) {
    let mut cleanup = transaction.clone();
    cleanup.put("$sequence", Value::from(sequence_text(transaction).as_str()));
    context.enqueue_delete("document", php_std::Value::Array(cleanup.plain_copy()).to_json()).await;
}

fn status(status: &str) -> Document {
    let mut update = Document::default();
    update.put("status", Value::from(status));
    update
}

/// Marks a claimed transaction that wrote nothing `failed`. When that cannot be stored, it is tried
/// again after the answer, which a stopping process waits for.
async fn fail(context: &ActionContext<'_>, commits: &Commits, db: &Database, id: &str) {
    if store_failed(db, id).await {
        commits.add(CommitState::Failed);
        return;
    }
    if context.is_shadow() || appwrite_core::shadow::dry_run().is_some() {
        return;
    }
    let (commits, db, id) = (commits.clone(), db.clone(), id.to_owned());
    context.jobs().spawn(async move {
        for seconds in FAILED_RETRIES {
            utopia_async::sleep(Duration::from_secs(seconds)).await;
            if store_failed(&db, &id).await {
                commits.add(CommitState::Failed);
                return;
            }
        }
        tracing::error!("a transaction failed, but its status could not be stored");
    });
}

/// Whether `failed` is stored, which an error raised after its commit does not change.
async fn store_failed(db: &Database, id: &str) -> bool {
    let stored = db.authorization().skip(db.update_document("transactions", id, status("failed"))).await;
    stored.map_or_else(|error| db.failed_after_commit(&error), |_| true)
}

/// `$claim()`: the transaction read again under a lock and marked `status`, so a concurrent
/// commit cannot apply its operations twice, a rollback cannot follow a commit, and staging,
/// which takes the same lock, cannot add operations after they are read. A commit passes
/// `expected`, the operations it read, and claims only a transaction whose locked row counts that
/// many.
/// `writing` is set before the write.
async fn claim(
    db: &Database,
    trusted: bool,
    id: &str,
    new: &str,
    expected: Option<usize>,
    writing: &AtomicBool,
) -> Result<Claim> {
    let work = replay::with_transaction(db, || async move {
        // A retry starts over: a failed attempt rolled its write back.
        writing.store(false, Ordering::SeqCst);
        let current = db.get_document("transactions", id, Vec::new(), true).await?;
        if !staging::pending(&current) {
            return Ok(Claim::Settled);
        }
        if expected.is_some_and(|expected| current.get("operations") != Some(&Value::Int(expected as i64))) {
            return Ok(Claim::Staged);
        }
        writing.store(true, Ordering::SeqCst);
        Ok(Claim::Taken(db.update_document("transactions", id, status(new)).await?))
    });
    Ok(if trusted { db.authorization().skip(work).await? } else { work.await? })
}
