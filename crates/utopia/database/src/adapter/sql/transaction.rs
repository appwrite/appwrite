//! Transactions: one per connection, nested ones as savepoints.
//!
//! PHP: `SQL::startTransaction()`, `commitTransaction()`,
//! `rollbackTransaction()`, `abandonTransaction()`, and `Postgres`'s and
//! `SQLite`'s overrides.

use super::{Engine, Sql};
use crate::adapter::Adapter;
use crate::error::{Error, Result};

/// `new TransactionException($prefix.$e->getMessage(), $e->getCode(), $e)`.
fn transaction_error(prefix: &str, e: Error) -> Error {
    let state = e.state().map(|s| s.as_bytes().to_vec());
    let mut error = Error::transaction(format!("{prefix}{}", e.message()));
    if let Some(state) = state {
        error = error.with_string_code(&state);
    }
    error.with_previous(e)
}

/// Whether `error`, or a cause of it, is the engine's answer that it rolled
/// the transaction back: SQLSTATE class 40 (a deadlock, a serialization
/// failure), except `40003`, which leaves the result open.
pub(crate) fn rolled_back(error: &Error) -> bool {
    std::iter::successors(Some(error), |e| e.previous()).any(|cause| {
        cause.kind() == crate::Kind::Driver
            && cause.state().is_some_and(|state| state.starts_with("40") && state != "40003")
    })
}

impl Sql {
    fn depth(&self) -> i64 {
        self.state().lock().in_transaction
    }

    fn set_depth(&self, depth: i64) {
        self.state().lock().in_transaction = depth;
    }

    /// Runs `sql` as SQLite's transaction statements run (`prepare()`, then
    /// `execute()`).
    async fn sqlite_statement(&self, sql: &str) -> Result<bool> {
        // `$this->prepare($sql)->execute()`: the statement itself, not
        // `execute()`, so the profiler does not log it (PHP
        // `SQLite::startTransaction()`, `commitTransaction()`,
        // `rollbackTransaction()`).
        let mut prepared = self.prepare_read(sql).await?;
        self.run(&mut prepared).await
    }

    /// `startTransaction()`: a transaction, or a savepoint inside one.
    pub(crate) async fn start_transaction(&self) -> Result<bool> {
        let depth = self.depth();
        let result: Result<bool> = async {
            if self.engine == Engine::Sqlite {
                if depth == 0 {
                    if self.connection.lock().await.in_transaction() {
                        self.sqlite_statement("ROLLBACK").await?;
                    }
                    return self.sqlite_statement("BEGIN IMMEDIATE").await;
                }
                return self.sqlite_statement(&format!("SAVEPOINT transaction{depth}")).await;
            }
            if depth == 0 {
                let in_transaction = self.connection.lock().await.in_transaction();
                // A pooled connection can report a transaction it no longer
                // holds: the cleanup rollback is best effort.
                let _ = if in_transaction {
                    self.connection.lock().await.rollback().await
                } else {
                    async {
                        let mut prepared = self.prepare_read("ROLLBACK").await?;
                        self.run(&mut prepared).await.map(|_| ())
                    }
                    .await
                };
                self.connection.lock().await.begin().await.map(|()| true)
            } else {
                self.connection.lock().await.batch(&format!("SAVEPOINT transaction{depth}")).await.map(|_| true)
            }
        }
        .await;
        match result {
            Err(e) if e.kind() == crate::Kind::Driver => Err(transaction_error("Failed to start transaction: ", e)),
            Err(e) => Err(e),
            Ok(false) => Err(Error::transaction("Failed to start transaction")),
            Ok(true) => {
                self.set_depth(depth + 1);
                Ok(true)
            }
        }
    }

    /// `commitTransaction()`: commits the outermost transaction, releases a
    /// savepoint (SQLite) or only counts down a nested one.
    ///
    /// Fails ([`crate::Kind::Unconfirmed`]) when the commit was sent but its
    /// result could not be confirmed.
    pub(crate) async fn commit_transaction(&self) -> Result<bool> {
        let result = self.commit_inner().await;
        if self.engine == Engine::Postgres && self.depth() == 0 {
            self.engine_state().local_timeout = Some(0);
        }
        result
    }

    async fn commit_inner(&self) -> Result<bool> {
        let depth = self.depth();
        if depth == 0 {
            return Ok(false);
        }
        if self.engine == Engine::Sqlite {
            let result = if depth > 1 {
                let r = self.sqlite_statement(&format!("RELEASE SAVEPOINT transaction{}", depth - 1)).await;
                if r.is_ok() {
                    self.set_depth(depth - 1);
                }
                r
            } else {
                let r = self.sqlite_statement("COMMIT").await;
                if r.is_ok() {
                    self.set_depth(0);
                }
                r
            };
            return result.map_err(|e| match e.kind() {
                crate::Kind::Driver => transaction_error("Failed to commit transaction: ", e),
                _ => e,
            });
        }
        let mut connection = self.connection.lock().await;
        if !connection.in_transaction() {
            self.set_depth(0);
            return Err(Error::transaction(
                "Failed to commit transaction: the connection no longer holds the transaction",
            ));
        }
        if depth > 1 {
            self.set_depth(depth - 1);
            return Ok(true);
        }
        // a transaction lost with the connection has its COMMIT refused before it is sent
        let unsent = connection.lost_transaction();
        match connection.commit().await {
            Ok(()) => {
                self.set_depth(0);
                Ok(true)
            }
            // COMMIT was sent: only the engine's own answer says that it stored nothing
            Err(e) if unsent || rolled_back(&e) => Err(transaction_error("Failed to commit transaction: ", e)),
            Err(e) => {
                Err(Error::unconfirmed("Failed to commit transaction: the commit could not be confirmed")
                    .with_previous(e))
            }
        }
    }

    /// `rollbackTransaction()`: rolls back to the innermost savepoint, or
    /// the whole transaction.
    pub(crate) async fn rollback_transaction(&self) -> Result<bool> {
        let result = self.rollback_inner().await;
        if self.engine == Engine::Postgres {
            self.engine_state().local_timeout = if self.depth() == 0 { Some(0) } else { None };
        }
        result
    }

    async fn rollback_inner(&self) -> Result<bool> {
        let depth = self.depth();
        if depth == 0 {
            return Ok(false);
        }
        let result: Result<bool> = async {
            if depth > 1 {
                let statement = format!("ROLLBACK TO transaction{}", depth - 1);
                if self.engine == Engine::Sqlite {
                    self.sqlite_statement(&statement).await?;
                } else {
                    self.connection.lock().await.batch(&statement).await?;
                }
                self.set_depth(depth - 1);
                return Ok(true);
            }
            let result = if self.engine == Engine::Sqlite {
                self.sqlite_statement("ROLLBACK").await?;
                true
            } else {
                self.connection.lock().await.rollback().await.map(|()| true)?
            };
            self.set_depth(0);
            Ok(result || self.engine == Engine::Sqlite)
        }
        .await;
        match result {
            Err(e) => {
                self.set_depth(0);
                let state = e.state().map(|s| s.as_bytes().to_vec());
                let mut error = Error::database(format!("Failed to rollback transaction: {}", e.message()));
                if let Some(state) = state {
                    error = error.with_string_code(&state);
                }
                Err(error.with_previous(e))
            }
            Ok(false) => Err(Error::transaction("Failed to rollback transaction")),
            Ok(true) => Ok(true),
        }
    }

    /// `abandonTransaction()`: rolls back what the connection still holds
    /// of a failed outermost attempt.
    pub(crate) async fn abandon_transaction(&self) {
        let mut connection = self.connection.lock().await;
        if !connection.in_transaction() {
            return;
        }
        let _ = connection.rollback().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    /// Only the engine's own answer says that a commit stored nothing.
    #[test]
    fn a_commit_is_rolled_back_only_when_the_engine_says_so() {
        let driver = |state: &str| Error::new(Kind::Driver, "failed").with_string_code(state.as_bytes());
        for state in ["40001", "40P01", "40000"] {
            assert!(rolled_back(&driver(state)), "{state}");
            assert!(rolled_back(&transaction_error("Failed to commit transaction: ", driver(state))), "{state}");
        }
        for state in ["40003", "08006", "08S01", "57P01", "HY000", "70100"] {
            assert!(!rolled_back(&driver(state)), "{state}");
        }
        assert!(!rolled_back(&Error::transaction("Failed to commit transaction")));
    }
}
