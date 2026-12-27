//! What happens when a client opens a connection (PHP: `$server->onOpen` in `app/realtime.php`
//! with the resources of `app/init/realtime/connection.php`): the project it names is read,
//! its channels and subscriptions are checked, and it gets its greeting or a refusal.

use std::sync::Arc;

use appwrite_core::ErrorType;
use appwrite_core::config::env_int;
use appwrite_core::database::Project;
use appwrite_core::network::{client_ip, validate_origin};
use appwrite_core::platform::{RealtimeLimits, State, origin};
use serde_json::{Map, Value, json};
use tokio_websockets::CloseCode;
use utopia_abuse::time_limit::Redis;
use utopia_database::Authorization;
use utopia_database::datetime::Timestamp;
use utopia_http::Request;

use appwrite_core::response::AccountModel;
use appwrite_core::response::Render;

use crate::access::Binding;
use crate::caller::caller;
use crate::channels::{self, Subscription};
use crate::limit::limited;
use crate::owners::{Owners, Place};

/// `realtime_policy_violation`'s code: a frame code and a close code at once.
const POLICY_VIOLATION: u16 = 1008;
const TRY_AGAIN_LATER: u16 = 1013;
const ORIGIN_HEADER: &str = "origin";
/// `general_access_forbidden`'s status.
const FORBIDDEN: u16 = 401;
const SERVER_ERROR: u16 = 500;
const PROJECT_HEADER: &str = "x-appwrite-project";
/// The role of a connection nobody is signed in on (`Role::guests()`).
pub(crate) const GUESTS: &str = "guests";
const PROJECT_PARAMETER: &str = "project";
const CHANNELS_PARAMETER: &str = "channels";

/// A connection that was let in.
pub(crate) struct Opened {
    pub(crate) place: Option<Place>,
    pub(crate) owners: Arc<Owners>,
    pub(crate) binding: Option<Arc<Binding>>,
    pub(crate) project: String,
    pub(crate) greeting: String,
    pub(crate) subscriber: String,
    pub(crate) limits: RealtimeLimits,
    /// The roles its subscriptions are entered under: admin mode's, else the user's (`User::getRoles`).
    pub(crate) roles: Vec<String>,
    pub(crate) subscriptions: Vec<(String, Subscription)>,
}

/// Why a connection was not let in: the code and the message of its `error` frame.
pub(crate) struct Refusal {
    pub(crate) code: u16,
    pub(crate) message: String,
}

impl Refusal {
    pub(crate) fn policy(message: impl Into<String>) -> Self {
        Self { code: POLICY_VIOLATION, message: message.into() }
    }

    /// The code the connection is closed with. None where PHP's code is an HTTP status, which
    /// is no close code: the connection then ends after the error frame, without a close frame.
    pub(crate) fn close(&self) -> Option<CloseCode> {
        CloseCode::try_from(self.code).ok()
    }
}

/// PHP's `APP_LIMIT_REALTIME_*`.
pub(crate) fn limits() -> RealtimeLimits {
    let limit = |name| env_int(name, 100).max(1) as usize;
    RealtimeLimits {
        subscriptions: limit("_APP_LIMIT_REALTIME_SUBSCRIPTIONS"),
        channels: limit("_APP_LIMIT_REALTIME_CHANNELS"),
        queries: limit("_APP_LIMIT_REALTIME_QUERIES"),
    }
}

/// The project the request names: its header, then its URL. None is the console's.
fn named(request: &Request) -> String {
    let header = request.header_line_or(PROJECT_HEADER, "");
    if !header.is_empty() {
        return header;
    }
    request.query_value(PROJECT_PARAMETER).unwrap_or("").to_owned()
}

pub(crate) async fn project(state: &State, id: &str) -> Result<Arc<Project>, Refusal> {
    if id.is_empty() || id == Project::CONSOLE {
        return Ok(state.projects.console());
    }
    let platform =
        state.databases.platform(Arc::new(Authorization::default())).map_err(|error| refused(state, &error))?;
    match state.projects.get(&platform, id).await {
        Ok(Some(project)) => Ok(project),
        Ok(None) => Err(Refusal::policy("Missing or unknown project ID")),
        Err(error) => Err(refused(state, &error)),
    }
}

/// Lets the connection of `request` in, or refuses it.
pub(crate) async fn open(state: &State, request: &Request, owners: &Arc<Owners>) -> Result<Opened, Refusal> {
    let project = project(state, &named(request)).await?;
    if !project.region.is_empty() && project.region != state.config.region {
        return Err(Refusal {
            code: FORBIDDEN,
            message: "Project is not accessible in this region. Please make sure you are using the correct endpoint"
                .to_owned(),
        });
    }

    let caller = caller(state, request, &project).await.map_err(|error| refused(state, &error))?;
    if websocket_disabled(&project) && !caller.privileged() {
        return Err(refused(state, &appwrite_core::Error::new(ErrorType::GeneralApiDisabled)));
    }
    let address = request
        .remote_addr()
        .map(|remote| {
            client_ip(remote, request.headers(), &state.config.trusted_headers, &state.config.trusted_proxies)
        })
        .unwrap_or_default();
    if busy(state, &address).await {
        return Err(Refusal { code: TRY_AGAIN_LATER, message: "Too many requests".to_owned() });
    }
    let origin = request.header_or_empty(ORIGIN_HEADER);
    if !origin.is_empty() {
        let rule = rule(state, request, &project).await.map_err(|error| refused(state, &error))?;
        let hosts = origin::allowed_hostnames(state, &project, true, request, rule.as_ref(), caller.console);
        let schemes = origin::allowed_schemes(state, &project, true, caller.console);
        validate_origin(origin, &hosts, &schemes, state.config.force_https).map_err(Refusal::policy)?;
    }
    // Admin mode has an owner even though it has no account channel in this project.
    let place =
        owners.admit(&project.id, caller.acting().map(|user| user.id.as_str()), &address).map_err(|_| Refusal {
            code: TRY_AGAIN_LATER,
            message: "Too many open connections. Close an existing connection and try again.".to_owned(),
        })?;
    let user = caller.subscriber();

    let limits = state.hooks.realtime_limits(&project, limits()).await.map_err(|error| refused(state, &error))?;
    let requested = channels::requested(request.query(CHANNELS_PARAMETER), limits).map_err(Refusal::policy)?;
    let names = channels::convert(requested, user);
    if !names.is_empty() && caller.acting().is_none() && guests_refused(&project) {
        return Err(Refusal::policy("This project does not allow guests to subscribe. Sign in first."));
    }
    let subscriptions = channels::subscriptions(&names, |name| request.query(name), limits).map_err(Refusal::policy)?;

    let mut identified = Vec::with_capacity(subscriptions.len());
    for subscription in subscriptions {
        let id = utopia_database::id::unique().map_err(|error| {
            tracing::error!(%error, "realtime open: no subscription ID");
            Refusal { code: SERVER_ERROR, message: "Error: Server Error".to_owned() }
        })?;
        identified.push((id, subscription));
    }
    let extension = match caller.acting() {
        Some(user) => {
            state.hooks.realtime_account(state, &project, user).await.map_err(|error| refused(state, &error))?
        }
        None => Vec::new(),
    };
    let greeting = json!({
        "type": "connected",
        "data": {
            "channels": names.iter().map(|name| key(name)).collect::<Vec<_>>(),
            "subscriptions": mapping(&identified),
            "user": caller.acting().map(|user| AccountModel {
                user,
                render: Render::default(),
                // PHP renders the greeting's account without naming an impersonator.
                impersonator_user_id: None,
                extension: &extension,
            }),
        }
    });
    let roles = match (&caller.admin, caller.acting()) {
        (Some(granted), _) => granted.clone(),
        (None, Some(user)) => user.roles(),
        (None, None) => vec![GUESTS.to_owned()],
    };
    Ok(Opened {
        binding: Binding::new(&project, &caller).map(Arc::new),
        place,
        owners: owners.clone(),
        project: project.id.clone(),
        greeting: greeting.to_string(),
        subscriber: user.to_owned(),
        limits,
        roles,
        subscriptions: identified,
    })
}

/// Whether the client's address opened too often. When the count cannot be kept, the connection
/// is let in, as the API lets a request in.
async fn busy(state: &State, ip: &str) -> bool {
    let Some(store) = state.abuse.clone().filter(|_| state.config.abuse) else {
        return false;
    };
    limited(Redis::new(store), ip, Timestamp::now().unix()).await.unwrap_or_else(|error| {
        tracing::warn!(%error, "abuse check failed");
        false
    })
}

/// The custom domain rule of the origin `request` comes from, when it serves `project`.
async fn rule(state: &State, request: &Request, project: &Project) -> appwrite_core::Result<Option<origin::Rule>> {
    let platform = state.databases.platform(Arc::new(Authorization::default()))?;
    let domain = origin::origin_domain(request);
    let document = origin::rule_document(state, &platform, domain.as_deref()).await?;
    Ok(origin::rule_for(state, project, &document))
}

/// Whether the project switched websockets off: `apis.websocket`, or `apis.realtime` as it was
/// once called.
fn websocket_disabled(project: &Project) -> bool {
    let name = if project.apis.get("websocket").is_some() { "websocket" } else { "realtime" };
    project.api_disabled(name)
}

/// Whether the project lets only signed-in users subscribe (`auths.realtimeGuests`).
pub(crate) fn guests_refused(project: &Project) -> bool {
    project.auth("realtimeGuests").is_some_and(|denied| denied.as_bool() == Some(true))
}

/// The refusal an error of the lookups becomes: its status and message, as PHP's handler
/// writes them. A server's fault is not told outside development.
pub(crate) fn refused(state: &State, error: &appwrite_core::Error) -> Refusal {
    let status = error.status();
    if (status == 0 || status >= SERVER_ERROR) && !state.config.development {
        tracing::error!(%error, "realtime open failed");
        return Refusal { code: status, message: "Error: Server Error".to_owned() };
    }
    Refusal { code: status, message: error.public_message().to_owned() }
}

/// A key of a PHP array as `json_encode()` writes it: a whole number where the text is one.
pub(crate) fn key(text: &str) -> Value {
    match text.parse::<i64>() {
        Ok(number) if number.to_string() == text => Value::from(number),
        _ => Value::from(text),
    }
}

/// Each subscription's ID by its key: a list when the keys count up from 0, as PHP writes one.
fn mapping(subscriptions: &[(String, Subscription)]) -> Value {
    let counts_up =
        subscriptions.iter().enumerate().all(|(place, (_, subscription))| subscription.key == place.to_string());
    if counts_up {
        return subscriptions.iter().map(|(id, _)| Value::from(id.as_str())).collect();
    }
    Value::Object(
        subscriptions
            .iter()
            .map(|(id, subscription)| (subscription.key.clone(), Value::from(id.as_str())))
            .collect::<Map<_, _>>(),
    )
}
