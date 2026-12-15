//! The auth hook's access times (PHP: `app/controllers/shared/api.php`, the
//! `api` group's auth hook: the project's, the user's and the user's teams'
//! `accessedAt`).

use std::sync::Arc;

use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Query};

use crate::database::{Databases, Project, filters};
use crate::platform::State;
use crate::platform::context::{Context, Mode};

/// Updates project and user `accessedAt` (once per 24h), without the
/// sub-queries (`updateDocument` returns the document decoded, and nothing
/// reads it), and with the user's, that of the teams it confirmed
/// ([`stamp_teams`]). Not in shadow mode, but for a dry run's user: its
/// project database buffers the stamps, so the write answers with them as
/// PHP's does.
pub(super) async fn track_access(context: &mut Context) {
    let dry_run = crate::shadow::dry_run().is_some();
    if context.state.is_shadow() && !dry_run {
        return;
    }
    let now = Timestamp::now();
    let threshold = now.add_seconds(-86_400);
    let state = context.state.clone();
    if !dry_run {
        stamp_project(&state, &context.project, now, context.scope());
    }
    let Some(user) = &context.user else { return };
    if context.target_user.is_some() || user.accessed_at.map(|a| a >= threshold).unwrap_or(false) {
        return;
    }
    let user_id = user.id.clone();
    let user_seq = user.sequence;
    let in_project = !context.project.is_console() && context.mode != Mode::Admin;
    let team_ids: Vec<String> = if in_project {
        user.memberships.iter().filter(|m| m.confirm == Some(true)).map(|m| m.team_id.clone()).collect()
    } else {
        Vec::new()
    };
    let (db, lock_key) = if in_project {
        if !context.project_maintenance().await {
            return;
        }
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
    Databases::scope(&db, &context.scope());
    let teams_db = (!team_ids.is_empty()).then(|| db.clone());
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
    // Outside the user's lock, as in PHP, and before the action: the write
    // moves the teams' `$updatedAt`, which the Teams routes answer with.
    if let Some(db) = teams_db {
        stamp_teams(&db, team_ids, now, threshold).await;
    }
    if let Some(user) = context.user.as_mut() {
        user.accessed_at = Some(now);
    }
}

/// A team is active when one of its members is: stamps the teams of
/// `team_ids` whose `accessedAt` is older than `threshold`, or unset, with
/// `now`, so each team costs at most one write a day.
///
/// Unlike PHP, a failure does not fail the request: a project whose `teams`
/// collection has no `accessedAt` attribute yet (the migration adds it) would
/// otherwise answer every member's first request of the day with a 500. It is
/// logged without the ids or times.
async fn stamp_teams(db: &Database, team_ids: Vec<String>, now: Timestamp, threshold: Timestamp) {
    let mut updates = Document::default();
    updates.put("accessedAt", now.into());
    let queries = vec![
        Query::equal("$id", team_ids),
        Query::or([Query::less_than("accessedAt", threshold.format()), Query::is_null("accessedAt")]),
    ];
    if let Err(e) = db.update_documents("teams", updates, queries, utopia_database::database::BATCH_SIZE, None).await {
        tracing::warn!(kind = ?e.kind(), "team access update failed");
    }
}

/// Updates `project`'s `accessedAt` to `now` in the background when it is older than a day, once
/// across the processes (the `lock:platform:projects:<id>:accessedAt` lock), without its
/// sub-queries; the console's is never stamped. Not in shadow mode.
pub(in crate::platform) fn stamp_project(state: &Arc<State>, project: &Arc<Project>, now: Timestamp, scope: String) {
    if state.is_shadow() || project.is_console() || project.accessed_at.is_some_and(|a| a >= now.add_seconds(-86_400)) {
        return;
    }
    let project = project.clone();
    let state = state.clone();
    utopia_async::spawn(async move {
        let Ok(db) = state.databases.platform(Databases::unchecked()) else { return };
        Databases::scope(&db, &scope);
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
