//! `PATCH /v1/databases/transactions/:transactionId`:
//! `Modules/Databases/Http/Databases/Transactions/Update.php`, which TablesDB's `updateTransaction`
//! extends ([`update`]).
//!
//! A rollback, and a commit of a transaction that staged nothing, are served here. A commit that
//! replays staged operations is left to PHP until [`crate::transaction`] can replay them.

use std::sync::atomic::{AtomicBool, Ordering};

use utopia_database::{Document, Value};
use utopia_http::{Method, Response};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::event::delete_message;
use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::Database;

use super::GROUPS;
use crate::http::database_fields::StrictFlag;
use crate::unported::Unported;
use crate::write::WRITE_LIMITS;
use crate::{staging, transaction};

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
    update(context, &params.transaction_id, params.commit, params.rollback).await
}

/// What the claim under the transaction's lock found.
enum Claim {
    /// Not pending when the lock was taken, or not readable.
    Settled,
    /// Operations are staged: the commit has to replay them.
    Staged,
    /// Now `status`.
    Taken(Document),
}

/// `Transactions\Update::action()`.
pub(crate) async fn update(
    context: &mut ActionContext<'_>,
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
    if found.is_empty() || transaction::mismatch(&found) {
        return Err(Error::with_params(ErrorType::TransactionNotFound, &[id]));
    }
    if !staging::pending(&found) {
        return Err(Error::new(ErrorType::TransactionNotReady));
    }
    if staging::expired(&found)? {
        return Err(Error::new(ErrorType::TransactionExpired));
    }

    // `Context::commit()` marks the request as past PHP's replay: it is called once the claim has
    // written, and not before, so a commit that finds operations staged under the lock can still be
    // declined to PHP.
    let writing = AtomicBool::new(false);
    let claimed = if commit {
        // Operations staged: PHP replays them. Nothing is written yet, so it may serve the request.
        if transaction::staged_any(&db, &found).await? {
            return Err(context.refuse(Unported::Transaction));
        }
        let outcome = claim(&db, trusted, id, "committing", true, &writing).await;
        if writing.load(Ordering::SeqCst) {
            context.commit();
        }
        match outcome? {
            Claim::Taken(_) => {}
            Claim::Settled => return Err(Error::new(ErrorType::TransactionNotReady)),
            // Staging took the lock first: nothing was written, so PHP replays what it staged.
            Claim::Staged => return Err(context.refuse(Unported::Transaction)),
        }
        // Nothing to replay: committed, whoever asked. A failure settles the claimed transaction as
        // failed, as `Update.php` does, rather than leave it `committing`.
        let finished = db.authorization().skip(db.update_document("transactions", id, status("committed"))).await;
        match finished {
            Ok(done) if done.is_empty() => found,
            Ok(done) => done,
            Err(error) => {
                let _ = db.authorization().skip(db.update_document("transactions", id, status("failed"))).await;
                return Err(error.into());
            }
        }
    } else {
        let outcome = claim(&db, trusted, id, "rolled_back", false, &writing).await;
        if writing.load(Ordering::SeqCst) {
            context.commit();
        }
        match outcome? {
            Claim::Taken(rolled_back) => rolled_back,
            Claim::Settled | Claim::Staged => return Err(Error::new(ErrorType::TransactionNotReady)),
        }
    };

    // The worker removes what the transaction staged: its `$sequence` goes as a string.
    let mut cleanup = claimed.clone();
    cleanup.put("$sequence", Value::from(sequence_text(&claimed).as_str()));
    let document = php_std::Value::Array(cleanup.plain_copy()).to_json();
    let message = delete_message(&context.project().message_payload(), "document", document);
    context.events().deletes.push(message);

    super::render(&claimed)
}

fn status(status: &str) -> Document {
    let mut update = Document::default();
    update.put("status", Value::from(status));
    update
}

/// `$claim()`: the transaction read again under a lock and marked `status`, so a concurrent
/// commit cannot apply its operations twice, a rollback cannot follow a commit, and staging,
/// which takes the same lock, cannot add operations after they are read. A commit passes
/// `empty` to claim only a transaction with nothing staged. `writing` is set before the write.
async fn claim(db: &Database, trusted: bool, id: &str, new: &str, empty: bool, writing: &AtomicBool) -> Result<Claim> {
    let work = db.with_transaction(|| async move {
        // A retry starts over: a failed attempt rolled its write back.
        writing.store(false, Ordering::SeqCst);
        let current = db.get_document("transactions", id, Vec::new(), true).await?;
        if !staging::pending(&current) {
            return Ok(Claim::Settled);
        }
        if empty && transaction::staged_any(db, &current).await? {
            return Ok(Claim::Staged);
        }
        writing.store(true, Ordering::SeqCst);
        Ok(Claim::Taken(db.update_document("transactions", id, status(new)).await?))
    });
    Ok(if trusted { db.authorization().skip(work).await? } else { work.await? })
}
