//! The session a socket was opened with can be extended. A JWT deadline stays fixed.

use std::sync::Arc;
use std::time::Duration;

use appwrite_core::auth::{identity, session_active};
use appwrite_core::database::{Project, documents};
use appwrite_core::platform::State;
use utopia_database::Authorization;
use utopia_database::datetime::Timestamp;

use crate::caller::{Caller, INVALIDATED, admin_roles};
use crate::index::Listening;
use crate::open::project;

const LOOKUP: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct Expiry {
    deadline: Option<i64>,
    session: Option<Box<Binding>>,
}

/// Identify the original session without keeping the opening credentials.
struct Binding {
    project_sequence: String,
    console: bool,
    user: String,
    user_sequence: String,
    session: String,
    created: Option<Timestamp>,
    target: Option<(String, String)>,
    token: Option<i64>,
}

impl Expiry {
    pub(crate) fn new(project: &Project, caller: &Caller) -> Self {
        let token = caller.token_expire;
        let mut expiry = Self { deadline: token, session: None };
        let (Some(user), Some(session)) = (&caller.user, &caller.session) else { return expiry };
        let Some(end) = session.expire.map(|time| time.unix()) else { return expiry };
        if token.is_some_and(|time| time <= end) {
            return expiry;
        }
        expiry.deadline = Some(end);
        expiry.session = Some(Box::new(Binding {
            project_sequence: project.sequence.clone(),
            console: caller.console,
            user: user.id.clone(),
            user_sequence: user.sequence.clone(),
            session: session.id.clone(),
            created: session.created_at,
            target: caller.target.as_ref().map(|target| (target.id.clone(), target.sequence.clone())),
            token,
        }));
        expiry
    }

    pub(crate) fn expired(&self) -> bool {
        self.deadline.is_some_and(|time| time <= Timestamp::now().unix())
    }

    /// Check only at the old deadline. The pending frame stays queued throughout the read.
    pub(crate) async fn renew(&mut self, state: &State, id: &str, listening: &Listening) -> bool {
        let Some(session) = self.session.as_ref() else { return false };
        if session.token.is_some_and(|time| time <= Timestamp::now().unix()) {
            return false;
        }
        let Ok(Some(end)) = tokio::time::timeout(LOOKUP, session.extension(state, id, listening)).await else {
            return false;
        };
        self.deadline = Some(session.token.map_or(end, |token| token.min(end)));
        !self.expired()
    }
}

impl Binding {
    async fn extension(&self, state: &State, id: &str, listening: &Listening) -> Option<i64> {
        let project = project(state, id).await.ok()?;
        if project.sequence != self.project_sequence {
            return None;
        }
        let home = if self.console { state.projects.console() } else { project.clone() };
        let authorization = Arc::new(Authorization::default());
        let users = if home.is_console() {
            state.databases.platform(authorization).ok()?
        } else {
            state.databases.project(&home, authorization).ok()?
        };
        let user = documents::load_user(&users, &self.user).await.ok()??;
        let invalidated = home.auth(INVALIDATED).and_then(serde_json::Value::as_str);
        if user.sequence != self.user_sequence
            || user.status == Some(false)
            || !session_active(&user, &self.session, invalidated)
        {
            return None;
        }
        let session = user.sessions.matching(|stored| stored.id() == self.session).next()?;
        if session.created_at != self.created || identity::factors_owed(&user, Some(&session)) {
            return None;
        }
        // An impersonated connection follows the actor's session and the target's roles.
        let acting = if let Some((id, sequence)) = &self.target {
            if user.impersonator != Some(true) {
                return None;
            }
            let target = documents::load_user(&users, id).await.ok()??;
            if target.sequence != *sequence || target.status == Some(false) {
                return None;
            }
            target
        } else {
            user
        };
        let roles = if self.console && !project.is_console() {
            admin_roles(state, &project, &acting).ok()?
        } else {
            acting.roles()
        };
        listening.same_roles(&roles).then_some(session.expire?.unix())
    }
}
