use std::sync::Arc;
use std::time::Duration;

use php_std::json::{self, Flags};
use serde_json::Value;
use utopia_client::{Client, PublicInternet, RequestBuilder};

use crate::Error;

pub(crate) fn client() -> Client {
    Client::new()
        .with_destinations(Arc::new(PublicInternet::new()))
        .with_timeout(Duration::from_secs(30))
        .with_connect_timeout(Duration::from_secs(10))
        .with_follow_redirects(false)
}

pub(crate) fn json<'a>(request: RequestBuilder<'a>, body: &Value) -> Result<RequestBuilder<'a>, Error> {
    let bytes = json::to_vec(body, Flags::NONE).map_err(|_| Error::Request)?;
    Ok(request.header("content-type", "application/json").header("accept", "application/json").body(bytes))
}
