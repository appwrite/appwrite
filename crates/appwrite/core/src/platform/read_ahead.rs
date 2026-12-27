//! Cache loads started while the request's project is resolved: what the edition's hooks read
//! ([`super::Hooks::read_ahead`]), the session's user, and what the route's action reads
//! ([`super::Labels::read_ahead`]). Their keys come from the copy of
//! the project kept in process, which the project's lookup confirms or replaces; a load whose
//! key the request does not use again is not served (`utopia_cache::ReadAhead`).

use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

use lru::LruCache;
use utopia_cache::ReadAhead as Scope;
use utopia_database::{Database, Document};

use super::context::{Context, Mode};
use super::hooks::resources::{project, query_or_header, user};
use super::{BoxFuture, ReadAhead};
use crate::database::{Databases, Project};

/// Starts the loads, in the request's read-ahead scope: nothing outside one, for the console or
/// an unknown project, and in a dry run (whose project database is a buffer of its own).
pub(super) fn start<'a>(context: &Context, platform_db: &'a Database) -> Option<BoxFuture<'a, ()>> {
    if !Scope::active() || crate::shadow::dry_run().is_some() {
        return None;
    }
    let project_id = project::from_old_path(context)
        .unwrap_or_else(|| query_or_header(&context.request, "project", "x-appwrite-project"));
    if project_id.is_empty() || project_id == Project::CONSOLE {
        return None;
    }
    let state = context.state.clone();
    let project = state.projects.peek(&project_id)?;
    let own = in_project(context, project.clone());
    Some(Box::pin(async move {
        state.hooks.read_ahead(&project, platform_db).await;
        if let Some(own) = own {
            own.await;
        }
    }))
}

/// The loads from the project's own database: nothing in admin mode, whose users are the
/// console's.
fn in_project(context: &Context, project: Arc<Project>) -> Option<BoxFuture<'static, ()>> {
    let request = &context.request;
    if query_or_header(request, "mode", "x-appwrite-mode") == Mode::Admin.name() {
        return None;
    }
    let state = context.state.clone();
    if !state.hooks.project_read_ahead(&project, &state.config.region) {
        return None;
    }
    let authorization = context.authorization.clone();
    let db = state.databases.project(&project, authorization.clone()).ok()?;
    let scope = context.scope();
    Databases::scope(&db, &scope);
    let cookie = state.hooks.project_names(&project).session;
    let ((session_user, _), _) = user::session_in(request, &cookie, state.hooks.session_cookie(context));
    let route = context.route.labels().read_ahead;
    let params = context.path_params.clone();
    Some(Box::pin(async move {
        if !session_user.is_empty() {
            db.read_ahead_document("users", &session_user).await;
        }
        if let Some(route) = route {
            let ahead = ReadAhead {
                state: &state,
                project: &project,
                db: &db,
                authorization: &authorization,
                params: &params,
                scope: &scope,
            };
            route(&ahead).await;
        }
    }))
}

/// How many documents the process remembers the sequences of.
const REMEMBERED: usize = 8192;

/// Sequences by project, collection and document ID ([`remember`]).
type Sequences = Option<LruCache<(String, String, String), String>>;

static SEQUENCES: Mutex<Sequences> = Mutex::new(None);

fn sequences() -> std::sync::MutexGuard<'static, Sequences> {
    SEQUENCES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Remembers the sequence of `document` of `collection` in `project`, a parent whose sequence
/// names the collection of its children (a database's, a bucket's), for a later request's
/// [`ReadAhead::sequence`].
pub fn remember(project: &str, collection: &str, document: &Document) {
    let sequence = crate::database::documents::sequence_text(document);
    if sequence.is_empty() || document.id().is_empty() {
        return;
    }
    let capacity = NonZeroUsize::new(REMEMBERED).unwrap_or(NonZeroUsize::MIN);
    sequences()
        .get_or_insert_with(|| LruCache::new(capacity))
        .put((project.to_owned(), collection.to_owned(), document.id().to_owned()), sequence);
}

impl ReadAhead<'_> {
    /// The sequence [`remember`] last saw for document `id` of `collection` in the project.
    pub fn sequence(&self, collection: &str, id: &str) -> Option<String> {
        let key = (self.project.id.clone(), collection.to_owned(), id.to_owned());
        sequences().as_mut().and_then(|sequences| sequences.get(&key).cloned())
    }
}
