//! What happens when a client opens a connection (PHP: `$server->onOpen` in `app/realtime.php`
//! with the resources of `app/init/realtime/connection.php`): the project it names is read,
//! its channels and subscriptions are checked, and it gets its greeting or a refusal.
//!
//! The rate limit, the limits on connections and the origin check are not in it yet.

use std::sync::Arc;

use appwrite_core::ErrorType;
use appwrite_core::config::env_int;
use appwrite_core::database::Project;
use appwrite_core::platform::State;
use serde_json::{Map, Value, json};
use tokio_websockets::CloseCode;
use utopia_database::Authorization;
use utopia_http::Request;

use appwrite_core::response::AccountModel;
use appwrite_core::response::Render;

use crate::caller::caller;
use crate::channels::{self, Limits, Subscription};

/// `realtime_policy_violation`'s code: a frame code and a close code at once.
const POLICY_VIOLATION: u16 = 1008;
/// `general_access_forbidden`'s status.
const FORBIDDEN: u16 = 401;
const SERVER_ERROR: u16 = 500;
/// The close code of a refusal whose code is an HTTP status: this plus the status. A status is
/// no close code a client may be sent.
const STATUS_CLOSE: u16 = 4000;
const PROJECT_HEADER: &str = "x-appwrite-project";
const PROJECT_PARAMETER: &str = "project";
const CHANNELS_PARAMETER: &str = "channels";

/// A connection that was let in.
pub(crate) struct Opened {
    pub(crate) project: String,
    pub(crate) greeting: String,
    pub(crate) subscriptions: Vec<(String, Subscription)>,
}

/// Why a connection was not let in: the code and the message of its `error` frame.
pub(crate) struct Refusal {
    pub(crate) code: u16,
    pub(crate) message: String,
}

impl Refusal {
    fn policy(message: impl Into<String>) -> Self {
        Self { code: POLICY_VIOLATION, message: message.into() }
    }

    /// The code the connection is closed with.
    pub(crate) fn close(&self) -> CloseCode {
        let code = match self.code {
            1000..=4999 => self.code,
            status @ 100..=999 => STATUS_CLOSE + status,
            _ => STATUS_CLOSE + SERVER_ERROR,
        };
        CloseCode::try_from(code).unwrap_or(CloseCode::INTERNAL_SERVER_ERROR)
    }
}

/// PHP's `APP_LIMIT_REALTIME_*`.
fn limits() -> Limits {
    let limit = |name| env_int(name, 100).max(1) as usize;
    Limits {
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

async fn project(state: &State, id: &str) -> Result<Arc<Project>, Refusal> {
    if id.is_empty() || id == Project::CONSOLE {
        return Ok(state.projects.console());
    }
    let failed = |error: &dyn std::fmt::Display| {
        tracing::error!(%error, "realtime open: the project could not be read");
        Refusal { code: SERVER_ERROR, message: "Error: Server Error".to_owned() }
    };
    let platform = state.databases.platform(Arc::new(Authorization::default())).map_err(|error| failed(&error))?;
    match state.projects.get(&platform, id).await {
        Ok(Some(project)) => Ok(project),
        Ok(None) => Err(Refusal::policy("Missing or unknown project ID")),
        Err(error) => Err(failed(&error)),
    }
}

/// Lets the connection of `request` in, or refuses it.
pub(crate) async fn open(state: &State, request: &Request) -> Result<Opened, Refusal> {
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
    let user = caller.subscriber();

    let limits = limits();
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
    let greeting = json!({
        "type": "connected",
        "data": {
            "channels": names.iter().map(|name| key(name)).collect::<Vec<_>>(),
            "subscriptions": mapping(&identified),
            "user": caller.acting().map(|user| AccountModel {
                user,
                render: Render::default(),
                impersonator_user_id: caller.target.as_ref().and(caller.user.as_ref()).map(|actor| actor.id.as_str()),
                extension: &[],
            }),
        }
    });
    Ok(Opened { project: project.id.clone(), greeting: greeting.to_string(), subscriptions: identified })
}

/// Whether the project switched websockets off: `apis.websocket`, or `apis.realtime` as it was
/// once called.
fn websocket_disabled(project: &Project) -> bool {
    let name = if project.apis.get("websocket").is_some() { "websocket" } else { "realtime" };
    project.api_disabled(name)
}

/// Whether the project lets only signed-in users subscribe (`auths.realtimeGuests`).
fn guests_refused(project: &Project) -> bool {
    project.auth("realtimeGuests").is_some_and(|denied| denied.as_bool() == Some(true))
}

/// The refusal an error of the lookups becomes: its status and message, as PHP's handler
/// writes them. A server's fault is not told outside development.
fn refused(state: &State, error: &appwrite_core::Error) -> Refusal {
    let status = error.status();
    if (status == 0 || status >= SERVER_ERROR) && !state.config.development {
        tracing::error!(%error, "realtime open failed");
        return Refusal { code: status, message: "Error: Server Error".to_owned() };
    }
    Refusal { code: status, message: error.public_message().to_owned() }
}

/// A key of a PHP array as `json_encode()` writes it: a whole number where the text is one.
fn key(text: &str) -> Value {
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
