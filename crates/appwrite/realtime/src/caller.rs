//! Who opens a connection (PHP: the `user` and `session` resources of
//! `app/init/realtime/connection.php`): the user of a session, of a JWT or of an account key.
//!
//! The lookups are the API's ([`appwrite_core::auth::identity`]). What differs from a request
//! is decided here, as PHP's realtime server decides it: a JWT may also come in the URL, a
//! session that still owes a factor signs nobody in, an account key counts on the console
//! project only, and a blocked user connects as a guest. An impersonator acts as the user it
//! names, and admin mode gives a member of the project's organization the roles of that
//! membership in place of the user's own.

use std::sync::Arc;

use appwrite_core::auth::{identity, roles};
use appwrite_core::database::Project;
use appwrite_core::database::documents::{Session, User};
use appwrite_core::platform::State;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::Value;
use utopia_database::Authorization;
use utopia_http::Request;

const ADMIN: &str = "admin";
const MODE_PARAMETER: &str = "mode";
const MODE_HEADER: &str = "x-appwrite-mode";
const TOKEN_PARAMETER: &str = "jwt";
const TOKEN_HEADER: &str = "x-appwrite-jwt";
const KEY_HEADER: &str = "x-appwrite-key";
const KEY_USER_HEADER: &str = "x-appwrite-user";
pub(crate) const INVALIDATED: &str = "sessionsInvalidatedAt";
/// What names the user to act as: the header, then the two spellings of the parameter.
const IMPERSONATED: [[&str; 3]; 3] = [
    ["x-appwrite-impersonate-user-id", "impersonateuserid", "impersonateUserId"],
    ["x-appwrite-impersonate-user-email", "impersonateemail", "impersonateEmail"],
    ["x-appwrite-impersonate-user-phone", "impersonatephone", "impersonatePhone"],
];

/// The one a connection acts as. A guest has no user.
#[derive(Default)]
pub(crate) struct Caller {
    pub(crate) user: Option<User>,
    /// The session the connection runs on, which it ends with.
    pub(crate) session: Option<Session>,
    /// When the JWT it was opened with expires.
    pub(crate) token_expire: Option<i64>,
    /// The user an impersonator acts as, in place of `user`.
    pub(crate) target: Option<User>,
    /// Whether it asked for admin mode, which carries the console's session.
    pub(crate) console: bool,
    /// The roles of admin mode, `None` outside it.
    pub(crate) admin: Option<Vec<String>>,
}

impl Caller {
    /// The user the connection sees and is seen as.
    pub(crate) fn acting(&self) -> Option<&User> {
        self.target.as_ref().or(self.user.as_ref())
    }

    /// The user ID its account channels are converted with. A console user in admin mode is
    /// no user of the project.
    pub(crate) fn subscriber(&self) -> &str {
        match (&self.admin, self.acting()) {
            (None, Some(user)) => &user.id,
            _ => "",
        }
    }

    /// Whether it may use an API the project switched off.
    pub(crate) fn privileged(&self) -> bool {
        self.admin.as_ref().is_some_and(|granted| roles::is_privileged(granted) || roles::is_key(granted))
    }
}

/// One of [`IMPERSONATED`] as `request` gives it.
fn named(request: &Request, [header, lower, camel]: [&str; 3]) -> String {
    if let Some(value) = request.header(header) {
        return value.to_owned();
    }
    let filled = |name: &str| request.query_value(name).filter(|value| !value.is_empty() && *value != "0");
    filled(lower).or_else(|| request.query_value(camel)).unwrap_or("").to_owned()
}

/// Whether `request` asks for admin mode (PHP's `Request::getMode()`).
fn admin(request: &Request) -> bool {
    let mode = request.query_value(MODE_PARAMETER).filter(|mode| !mode.is_empty());
    mode.unwrap_or_else(|| request.header_or_empty(MODE_HEADER)) == ADMIN
}

/// Who `request` signs in as on `project`.
pub(crate) async fn caller(state: &State, request: &Request, project: &Arc<Project>) -> Result<Caller> {
    let admin = admin(request);
    let authorization = Arc::new(Authorization::default());
    let platform = state.databases.platform(authorization.clone())?;
    let users = if admin || project.is_console() {
        platform.clone()
    } else {
        state.databases.project(project, authorization)?
    };
    // The project whose users these are: its session cookie and its `sessionsInvalidatedAt`.
    let home = if admin { state.projects.console() } else { project.clone() };
    let invalidated_at = home.auth(INVALIDATED).and_then(Value::as_str);
    let mut caller = Caller { console: admin, ..Caller::default() };

    let ((id, secret), _) = identity::session_in(request, &state.hooks.project_names(&home).session, true);
    if let Some((user, session)) = identity::session_user(&users, &id, &secret, invalidated_at).await?
        && !identity::factors_owed(&user, Some(&session))
    {
        (caller.user, caller.session) = (Some(user), Some(session));
    }

    let header = request.header_or_empty(TOKEN_HEADER);
    let token = if header.is_empty() { request.query_value(TOKEN_PARAMETER).unwrap_or("") } else { header };
    if !token.is_empty() {
        if caller.user.is_some() {
            return Err(Error::new(ErrorType::UserJwtAndCookieSet));
        }
        let expected = if admin { Project::CONSOLE } else { project.id.as_str() };
        if let Some(token) =
            identity::token_user(&state.config.signing_keys, token, expected, &users, invalidated_at).await?
            && !identity::factors_owed(&token.user, token.session.as_ref())
        {
            (caller.user, caller.session, caller.token_expire) = (Some(token.user), token.session, token.expire);
        }
    }

    let (key, key_user) = (request.header_or_empty(KEY_HEADER), request.header_or_empty(KEY_USER_HEADER));
    if !key.is_empty() && !key_user.is_empty() {
        // Refused rather than ignored, so that a client with only a key does not become a guest.
        if !project.is_console() {
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                "Account API keys can only be used with the console project.",
            ));
        }
        if caller.user.is_some() {
            return Err(Error::new(ErrorType::UserApiKeyAndSessionSet));
        }
        if let Some((user, _)) = identity::key_user(&platform, key_user, key).await? {
            (caller.user, caller.session, caller.token_expire) = (Some(user), None, None);
        }
    }

    // A blocked user is refused by the API; here it connects as a guest.
    if caller.user.as_ref().is_some_and(|user| user.status == Some(false)) {
        return Ok(Caller { console: admin, ..Caller::default() });
    }

    if let Some(user) = caller.user.as_ref().filter(|user| user.impersonator == Some(true)) {
        let [id, email, phone] = IMPERSONATED.map(|names| named(request, names));
        if let Some(target) = identity::impersonated(&users, &id, &email, &phone).await? {
            // It needs a session to count factors on, and a blocked user cannot be impersonated.
            if caller.session.as_ref().is_none_or(|session| identity::factors_owed(user, Some(session))) {
                return Err(Error::new(ErrorType::UserMoreFactorsRequired));
            }
            if target.status == Some(false) {
                return Err(Error::new(ErrorType::UserBlocked));
            }
            caller.target = Some(target);
        }
    }

    if let Some(user) = caller.acting().filter(|_| admin && !project.is_console()) {
        caller.admin = Some(admin_roles(state, project, user)?);
    }
    Ok(caller)
}

pub(crate) fn admin_roles(state: &State, project: &Project, user: &User) -> Result<Vec<String>> {
    let memberships = identity::membership_roles(user, project.team_id.as_deref().unwrap_or(""));
    if memberships.is_empty() {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }
    if !identity::reads(project, &user.roles()) {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let scopes = |role: &str| {
        let scopes = state.hooks.role_scopes(role);
        scopes.unwrap_or_else(|| roles::scopes(role).into_iter().map(str::to_owned).collect())
    };
    let granted = identity::granted(&memberships, &project.id, scopes);
    Ok(granted.into_iter().map(|(role, _)| role).collect())
}
