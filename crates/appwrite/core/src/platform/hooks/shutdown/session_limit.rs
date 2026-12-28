//! The session limit (PHP: `app/controllers/shared/api.php`, the `session`
//! group's shutdown hook reading `maxSessions`; hooks.json `session-limit`).

use serde_json::Value;
use utopia_database::Query;
use utopia_database::database::BATCH_SIZE;

use super::Job;
use crate::database::{Databases, QUERY_MAX_VALUES};

impl Job {
    /// The `session` group's limit: the user's oldest sessions beyond the
    /// project's `maxSessions` are deleted together. One cleanup runs for a
    /// user at a time ([`crate::cleanups::Cleanups`]).
    pub(super) async fn session_limit(&self) {
        let Some(user_id) = &self.session_user else { return };
        let limit = self.project.auths.get("maxSessions").and_then(Value::as_i64).unwrap_or(10);
        if limit == 0 {
            return;
        }
        let Some(mut cleanup) = self.state.cleanups.start(&self.project.id, user_id, limit) else { return };
        let Ok(db) = self.state.request_database(&self.route, &self.project, Databases::unchecked()) else { return };
        Databases::scope(&db, &self.scope);
        while let Some(limit) = cleanup.take() {
            let Ok(Some(user)) = crate::database::documents::load_user(&db, user_id).await else { break };
            let excess = user.sessions.len().saturating_sub(limit.max(0) as usize);
            if excess == 0 {
                continue;
            }
            let ids: Vec<&str> = user.sessions.iter().take(excess).map(|session| session.id.as_str()).collect();
            let mut left = excess;
            let mut failure = None;
            for chunk in ids.chunks(QUERY_MAX_VALUES as usize) {
                let queries = vec![Query::equal("$id", chunk.to_vec())];
                let deleted = Box::pin(db.with_transaction(|| {
                    let (db, queries) = (db.clone(), queries.clone());
                    async move {
                        db.delete_documents("sessions", queries, BATCH_SIZE, None).await?;
                        db.silent(db.purge_cached_document("users", user_id)).await
                    }
                }));
                if let Err(e) = deleted.await {
                    failure = Some(e);
                    break;
                }
                left -= chunk.len();
            }
            // Purged after an error too: the rows can be gone all the same.
            let _ = db.purge_cached_document("users", user_id).await;
            // The deleted sessions' live connections end too.
            crate::platform::context::mqtt_revoke(&self.state, &self.project.id, user_id).await;
            if let Some(e) = failure {
                // The user's next sign-in tries again.
                tracing::warn!(error = %e, left, "session limit delete failed");
                break;
            }
        }
    }
}
