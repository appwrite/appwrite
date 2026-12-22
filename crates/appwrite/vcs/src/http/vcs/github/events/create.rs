use appwrite_core::auth::hash_equals;
use appwrite_core::platform::{Context, Group, Labels, Reply, Route};
use appwrite_core::unported::refuse;
use appwrite_core::{Result, route};
use hmac::{Hmac, Mac};
use serde::Serialize;
use sha2::Sha256;
use utopia_http::Method;

use crate::event::{Delivery, Event};
use crate::link;
use crate::unported::Unported;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/vcs/github/events", namespace: "", name: "createVCSGitHubEvent", sdk: "",
    scopes: &["public"], groups: &[Group::Api, Group::Vcs], labels: Labels::NONE,
    serve: Rust(action),
);

#[derive(Serialize)]
struct Events {
    events: Vec<Event>,
}

/// Reads only, and declines before anything is sent, so PHP can always serve the delivery.
async fn action(context: &mut Context) -> Result<Reply> {
    let event = context.request.header_line_or("x-github-event", "");
    let signature = context.request.header_line_or("x-hub-signature-256", "");
    let secret = context.state.config.github_webhook_secret.expose();
    if !is_signed(secret, context.request.body(), &signature) {
        return Err(refuse(context, Unported::Signature));
    }
    let Some(delivery) = Delivery::parse(&event, context.request.body()) else {
        return Err(refuse(context, Unported::Payload));
    };
    let pools = link::pools(&context.state.config.databases);
    if pools.is_empty() {
        return Err(refuse(context, Unported::Region));
    }

    let db = context.platform_db()?;
    match link::needs_work(&db, &pools, &delivery).await {
        Ok(false) => {}
        Ok(true) => return Err(refuse(context, Unported::Work)),
        Err(_) => return Err(refuse(context, Unported::Lookup)),
    }

    let hooks = context.state.hooks.clone();
    if !hooks.forward_webhook(context).await {
        return Err(refuse(context, Unported::Region));
    }

    Ok(context.ok(&Events { events: delivery.events }))
}

fn is_signed(secret: &str, body: &[u8], signature: &str) -> bool {
    if secret.is_empty() {
        return false;
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(body);
    hash_equals(&format!("sha256={}", hex::encode(mac.finalize().into_bytes())), signature)
}
