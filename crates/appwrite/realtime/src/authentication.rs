//! A session supplied after the greeting replaces the socket's previous credentials.

use std::sync::Arc;

use appwrite_core::ErrorType;
use appwrite_core::auth::identity;
use appwrite_core::platform::State;
use appwrite_core::response::{AccountModel, Render};
use serde_json::{Value, json};
use utopia_database::Authorization;
use utopia_validators::object::{Text, Validator};

use crate::access::{Binding, expired};
use crate::caller::{Caller, INVALIDATED};
use crate::index::Listening;
use crate::open::{self, Opened, Refusal};

fn invalid(message: impl Into<String>) -> Refusal {
    Refusal { code: 1003, message: message.into() }
}

pub(crate) struct Session {
    pub(crate) user: String,
    pub(crate) binding: Arc<Binding>,
    pub(crate) roles: Vec<String>,
    pub(crate) reply: String,
}

async fn verify(state: &State, opened: &Opened, id: &str, secret: &str) -> Result<Session, Refusal> {
    let bad_session = || invalid("Session is not valid.");
    let refused = |error| open::refused(state, &error);
    let project = open::project(state, &opened.project).await?;
    let authorization = Arc::new(Authorization::default());
    let database = if project.is_console() {
        state.databases.platform(authorization)
    } else {
        state.databases.project(&project, authorization)
    }
    .map_err(refused)?;
    database.purge_cached_document("users", id).await.map_err(|error| refused(error.into()))?;
    let invalidated = project.auth(INVALIDATED).and_then(Value::as_str);
    let (user, session) =
        identity::session_user(&database, id, secret, invalidated).await.map_err(refused)?.ok_or_else(bad_session)?;
    if user.status == Some(false) {
        return Err(refused(appwrite_core::Error::new(ErrorType::UserBlocked)));
    }
    if identity::factors_owed(&user, Some(&session)) {
        return Err(refused(appwrite_core::Error::new(ErrorType::UserMoreFactorsRequired)));
    }
    if let Some(binding) = &opened.binding {
        if binding.impersonating() {
            return Err(invalid("Cannot re-authenticate on an impersonated connection."));
        }
        if binding.is_admin() {
            return Err(invalid("Cannot re-authenticate on an admin-mode connection."));
        }
    }
    let extension = state.hooks.realtime_account(state, &project, &user).await.map_err(refused)?;
    let account =
        AccountModel { user: &user, render: Render::default(), impersonator_user_id: None, extension: &extension };
    let reply = json!({"type":"response","data":{"to":"authentication","success":true,"user":account}}).to_string();
    let roles = user.roles();
    let user_id = user.id.clone();
    let caller = Caller { user: Some(user), session: Some(session), ..Caller::default() };
    let binding = Binding::new(&project, &caller).ok_or_else(bad_session)?;
    if expired(binding.deadline) {
        return Err(bad_session());
    }
    Ok(Session { user: user_id, binding: Arc::new(binding), roles, reply })
}

pub(crate) async fn authenticate(
    state: &State,
    opened: &mut Opened,
    listening: &Listening,
    data: &Value,
) -> Result<(), Refusal> {
    let value = data.get("session").ok_or_else(|| invalid("Payload is not valid. Session is required"))?;
    let validator = Text::new(2048);
    let Some(encoded) = value.as_str().filter(|_| validator.is_valid(value)) else {
        return Err(invalid(format!("session: {}", validator.description())));
    };
    let (id, secret) = identity::session_store(encoded);
    if id.is_empty() || secret.is_empty() {
        return Err(invalid("Session is not valid."));
    }
    // A permission event can race the credential read before the new user is
    // indexed. Read again once instead of installing an obsolete grant.
    for _ in 0..2 {
        let revision = listening.revision();
        let session = verify(state, opened, &id, &secret).await?;
        if listening.authenticate(opened, session, revision)? {
            return Ok(());
        }
    }
    Err(invalid("Session is not valid."))
}
