//! The `authDevice` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('authDevice'`): the account switching device the request
//! carries, in its cookie, `X-Appwrite-Device` or `X-Fallback-Cookies`.

use serde_json::Value;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, PermissionType, Query};

use super::user::session_store;
use crate::Result;
use crate::auth;
use crate::database::documents::{Attributes, Device};
use crate::platform::context::Context;

/// The device of the request, `None` when it carries none, the project has
/// account devices off, or the device is unknown, expired or its secret
/// does not verify.
///
/// The sessions a device holds are cached with it, and a session can be
/// deleted without the device being touched: PHP purges the verified device
/// from the cache and reads it again. A shadow process reads it past the
/// cache instead, and purges nothing.
///
/// Like PHP's, the resource sets the request's permission state.
pub(in crate::platform) async fn resolve(context: &mut Context) -> Result<Option<Device>> {
    context.authorization.set_status(true);
    if context.project.auth("accountDevices") == Some(&Value::Bool(false)) {
        return Ok(None);
    }
    let key = context.state.hooks.project_names(&context.project).device;
    let request = &context.request;
    let cookie = request.cookie(&key).or_else(|| request.cookie(&format!("{key}_legacy")));
    let mut store = cookie.map(session_store).unwrap_or_default();
    if store.0.is_empty()
        && store.1.is_empty()
        && let Some(header) = request.header("x-appwrite-device").filter(|h| !h.is_empty())
    {
        store = session_store(header);
    }
    if store.0.is_empty() && store.1.is_empty() {
        store = match request.header("x-fallback-cookies").map(serde_json::from_str::<Value>) {
            Some(Ok(Value::Object(map))) => match map.get(&key) {
                Some(Value::String(value)) => session_store(value),
                _ => Default::default(),
            },
            _ => Default::default(),
        };
    }
    let (id, secret) = store;
    if id.is_empty() || secret.is_empty() {
        return Ok(None);
    }

    let db = context.db()?;
    let authorization = db.authorization();
    let device = authorization.skip(db.get_document("devices", &id, Vec::new(), false)).await?;
    let verified = !device.is_empty()
        && device.string("secret").is_some_and(|hash| auth::token_verify(&secret, &hash))
        && device.datetime("expire").is_some_and(|expire| expire >= Timestamp::now());
    if !verified {
        return Ok(None);
    }

    let device: Document = if context.state.is_shadow() {
        let queries = vec![Query::equal("$id", [id.as_str()]), Query::limit(1)];
        authorization
            .skip(db.find("devices", queries, PermissionType::Read))
            .await?
            .into_iter()
            .next()
            .unwrap_or_default()
    } else {
        db.purge_cached_document("devices", &id).await?;
        authorization.skip(db.get_document("devices", &id, Vec::new(), false)).await?
    };
    if device.is_empty() {
        return Ok(None);
    }
    // The cookie value as received (`$store->encode()`), so an endpoint that extends the
    // device can issue it again.
    let mut device = Device::from(&device);
    device.cookie = crate::auth::proofs::session_store(&id, &secret)?;
    Ok(Some(device))
}
