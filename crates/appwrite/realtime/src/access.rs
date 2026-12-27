//! Re-read the identities that authorized an open socket, without retaining its credentials.

use std::collections::HashMap;
use std::sync::Arc;

use appwrite_core::auth::{identity, session_active};
use appwrite_core::database::{
    Project,
    documents::{self, User},
};
use appwrite_core::platform::State;
use utopia_database::Authorization;
use utopia_database::datetime::Timestamp;

use crate::caller::{Caller, INVALIDATED, admin_roles};
use crate::open::project;

/// Who a permission event can affect, including connections without any channels.
#[derive(Clone, Hash, Eq, PartialEq)]
pub(crate) enum Subject {
    User(String, String),
    Project(String),
    Team(String, String),
}

pub(crate) struct Binding {
    project: String,
    sequence: String,
    console: bool,
    user: String,
    user_sequence: String,
    session: Option<(String, Option<Timestamp>)>,
    target: Option<(String, String)>,
    admin: Option<(String, Vec<String>)>,
    token: Option<i64>,
    pub(crate) deadline: Option<i64>,
}

pub(crate) fn expired(deadline: Option<i64>) -> bool {
    deadline.is_some_and(|time| time <= Timestamp::now().unix())
}

pub(crate) struct Grant {
    pub(crate) roles: Arc<Vec<String>>,
    pub(crate) deadline: Option<i64>,
}

impl Binding {
    pub(crate) fn new(project: &Project, caller: &Caller) -> Option<Self> {
        let user = caller.user.as_ref()?;
        let session = caller.session.as_ref();
        let end = session.and_then(|s| s.expire).map(|time| time.unix());
        let admin = caller.admin.as_ref().map(|_| {
            let team = project.team_id.clone().unwrap_or_default();
            let roles = identity::membership_roles(caller.acting().unwrap_or(user), &team);
            (team, roles)
        });
        Some(Self {
            project: project.id.clone(),
            sequence: project.sequence.clone(),
            console: caller.console || project.is_console(),
            user: user.id.clone(),
            user_sequence: user.sequence.clone(),
            session: session.map(|s| (s.id.clone(), s.created_at)),
            target: caller.target.as_ref().map(|target| (target.id.clone(), target.sequence.clone())),
            admin,
            token: caller.token_expire,
            deadline: end.into_iter().chain(caller.token_expire).min(),
        })
    }

    pub(crate) fn impersonating(&self) -> bool {
        self.target.is_some()
    }

    pub(crate) fn is_admin(&self) -> bool {
        self.admin.is_some()
    }

    pub(crate) fn subjects(&self, roles: &[String]) -> Vec<Subject> {
        let home = if self.console { Project::CONSOLE } else { &self.project };
        let mut subjects = vec![Subject::User(home.to_owned(), self.user.clone())];
        if let Some((id, _)) = &self.target {
            subjects.push(Subject::User(home.to_owned(), id.clone()));
        }
        if let Some((team, _)) = &self.admin {
            subjects.push(Subject::Team(Project::CONSOLE.to_owned(), team.clone()));
        } else if !self.console {
            for role in roles {
                if let Some(team) = role.strip_prefix("team:").filter(|team| !team.contains('/')) {
                    subjects.push(Subject::Team(self.project.clone(), team.to_owned()));
                }
            }
        }
        if self.admin.is_some() || (!self.console && self.session.is_some()) {
            subjects.push(Subject::Project(self.project.clone()));
        }
        subjects
    }

    /// A failed read and an expired credential never grant even the event being checked.
    pub(crate) async fn check(&self, state: &State, reads: &mut Reads) -> Result<Grant, Denied> {
        if expired(self.token) {
            return Err(Denied::Unavailable);
        }
        let project = reads.project(state, &self.project).await?;
        if project.sequence != self.sequence {
            return Err(Denied::Unavailable);
        }
        let home = if self.console { state.projects.console() } else { project.clone() };
        let user = reads.user(state, &home, &self.user, &self.user_sequence).await?;
        let mut deadline = self.token;
        if let Some((id, created)) = &self.session {
            let invalidated = home.auth(INVALIDATED).and_then(serde_json::Value::as_str);
            if !session_active(&user, id, invalidated) {
                return Err(Denied::Revoked);
            }
            let session = user.sessions.matching(|stored| stored.id() == id).next().ok_or(Denied::Revoked)?;
            if session.created_at != *created || identity::factors_owed(&user, Some(&session)) {
                return Err(Denied::Revoked);
            }
            let end = session.expire.ok_or(Denied::Revoked)?.unix();
            deadline = Some(self.token.map_or(end, |token| token.min(end)));
        }
        let acting = if let Some((id, sequence)) = &self.target {
            if user.impersonator != Some(true) {
                return Err(Denied::Revoked);
            }
            reads.user(state, &home, id, sequence).await?
        } else {
            user
        };
        let roles = if let Some((team, original)) = &self.admin {
            if project.team_id.as_ref() != Some(team) || identity::membership_roles(&acting, team) != *original {
                return Err(Denied::Revoked);
            }
            admin_roles(state, &project, &acting).map_err(|_| Denied::Revoked)?
        } else {
            acting.roles()
        };
        Ok(Grant { roles: Arc::new(roles), deadline })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Denied {
    Revoked,
    Unavailable,
}

/// Read a document once per event even when a user has several open sockets.
#[derive(Default)]
pub(crate) struct Reads {
    projects: HashMap<String, Arc<Project>>,
    users: HashMap<(String, String), Arc<User>>,
}

impl Reads {
    async fn project(&mut self, state: &State, id: &str) -> Result<Arc<Project>, Denied> {
        if let Some(project) = self.projects.get(id) {
            return Ok(project.clone());
        }
        let found = project(state, id).await.map_err(|_| Denied::Unavailable)?;
        self.projects.insert(id.to_owned(), found.clone());
        Ok(found)
    }

    async fn user(&mut self, state: &State, home: &Project, id: &str, sequence: &str) -> Result<Arc<User>, Denied> {
        let key = (home.id.clone(), id.to_owned());
        let user = if let Some(user) = self.users.get(&key) {
            user.clone()
        } else {
            let authorization = Arc::new(Authorization::default());
            let users = if home.is_console() {
                state.databases.platform(authorization)
            } else {
                state.databases.project(home, authorization)
            }
            .map_err(|_| Denied::Unavailable)?;
            let found =
                documents::load_user(&users, id).await.map_err(|_| Denied::Unavailable)?.ok_or(Denied::Revoked)?;
            let user = Arc::new(found);
            self.users.insert(key, user.clone());
            user
        };
        if user.sequence != sequence {
            return Err(Denied::Unavailable);
        }
        if user.status == Some(false) {
            return Err(Denied::Revoked);
        }
        Ok(user)
    }
}
