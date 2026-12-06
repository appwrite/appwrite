//! The auth hook's access times (PHP: `app/controllers/shared/api.php`, the
//! `api` group's auth hook: the project's and the user's `accessedAt`).

use utopia_database::Document;
use utopia_database::datetime::Timestamp;

use crate::database::{Databases, filters};
use crate::platform::context::{Context, Mode};

/// Updates project and user `accessedAt` (once per 24h), without the
/// sub-queries (`updateDocument` returns the document decoded, and nothing
/// reads it). Not in shadow mode, but for a dry run's user: its project
/// database buffers the stamp, so the write answers with it as PHP's does.
pub(super) async fn track_access(context: &mut Context) {
    let dry_run = crate::shadow::dry_run().is_some();
    if context.state.is_shadow() && !dry_run {
        return;
    }
    let now = Timestamp::now();
    let threshold = now.add_seconds(-86_400);
    let state = context.state.clone();
    if !dry_run && !context.project.is_console() && context.project.accessed_at.map(|a| a < threshold).unwrap_or(true)
    {
        let project = context.project.clone();
        let state = state.clone();
        utopia_async::spawn(async move {
            let Ok(db) = state.databases.platform(Databases::unchecked()) else { return };
            let key = format!("lock:platform:projects:{}:accessedAt", project.id);
            let state2 = state.clone();
            let _ = state
                .lock
                .try_with_key(&key, async move {
                    let mut updates = Document::default();
                    updates.put("accessedAt", now.into());
                    let skipped = filters::names(filters::PROJECTS_SUBQUERIES);
                    let updated = db
                        .skip_filters(Some(skipped.as_slice()), db.update_document("projects", &project.id, updates))
                        .await;
                    match updated {
                        Ok(_) => state2.projects.forget(&project.id),
                        Err(e) => tracing::warn!(error = %e, "project access update failed"),
                    }
                })
                .await;
        });
    }
    let Some(user) = &context.user else { return };
    if context.target_user.is_some() || user.accessed_at.map(|a| a >= threshold).unwrap_or(false) {
        return;
    }
    let user_id = user.id.clone();
    let user_seq = user.sequence;
    let (db, lock_key) = if !context.project.is_console() && context.mode != Mode::Admin {
        match state.databases.project(&context.project, Databases::unchecked()) {
            Ok(db) => (db, format!("lock:project:{}:users:{}:accessedAt", context.project.sequence, user_seq)),
            Err(_) => return,
        }
    } else if dry_run {
        // The platform database has no overlay.
        return;
    } else {
        match state.databases.platform(Databases::unchecked()) {
            Ok(db) => (db, format!("lock:platform:{user_seq}:users:{user_id}:accessedAt")),
            Err(_) => return,
        }
    };
    // Before the action, as in PHP: an action that writes the user returns
    // it with its access time, and the action reads it too.
    let stamp = async move {
        let mut updates = Document::default();
        updates.put("accessedAt", now.into());
        let skipped = filters::names(filters::USERS_SUBQUERIES);
        let updated = db.skip_filters(Some(skipped.as_slice()), db.update_document("users", &user_id, updates)).await;
        if let Err(e) = updated {
            tracing::warn!(error = %e, "user access update failed");
        }
    };
    // A dry run takes no lock: the lock is a write to Redis.
    if dry_run {
        stamp.await;
    } else {
        let _ = state.lock.try_with_key(&lock_key, stamp).await;
    }
    if let Some(user) = context.user.as_mut() {
        user.accessed_at = Some(now);
    }
}
