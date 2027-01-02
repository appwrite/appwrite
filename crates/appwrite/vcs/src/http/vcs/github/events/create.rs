use appwrite_core::auth::hash_equals;
use appwrite_core::platform::{Context, Group, Labels, Reply, Route};
use appwrite_core::shadow::{self, Mode};
use appwrite_core::unported::{Reason, refuse};
use appwrite_core::{Error, ErrorType, Result, route};
use hmac::{Hmac, Mac};
use serde::Serialize;
use sha2::Sha256;
use utopia_http::Method;

use crate::event::{Delivery, Event};
use crate::link::{Region, Work, work};
use crate::unported::Unported;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/vcs/github/events", namespace: "", name: "createVCSGitHubEvent", sdk: "",
    scopes: &["public"], groups: &[Group::Api, Group::Vcs], labels: Labels { dry_run: true, ..Labels::NONE },
    serve: Rust(action),
);

#[derive(Serialize)]
struct Events {
    events: Vec<Event>,
}

/// What a shadow process answers, for PHP to compare with what it did.
#[derive(Serialize)]
struct Comparison {
    handed_over: Option<&'static str>,
    events: Vec<Event>,
}

/// Hand back before forwarding or writing so PHP never repeats either effect.
async fn action(context: &mut Context) -> Result<Reply> {
    if context.state.is_shadow() {
        return compare(context).await;
    }
    let (events, local) = check(context).await?;
    if let Some(reason) = local.reason() {
        return Err(refuse(context, reason));
    }

    let state = context.state.clone();
    if !state.hooks.forward_webhook(context).await {
        return Err(refuse(context, Unported::Region));
    }

    if matches!(local, Work::Close { .. }) {
        context.commit();
        local.apply(&context.platform_db()?).await?;
    }
    Ok(context.ok(&Events { events }))
}

/// Never forwards: PHP already sent the other regions their copies.
async fn compare(context: &mut Context) -> Result<Reply> {
    if !shadow::dry_run().is_some_and(|run| run.mode() == Mode::Replay && run.wants_effects()) {
        return Err(Error::new(ErrorType::GeneralAccessForbidden));
    }
    let (events, local) = check(context).await?;

    Ok(context.ok(&Comparison { handed_over: local.reason().map(Reason::name), events }))
}

/// The delivery's events, and why PHP has to serve it, if it has to.
async fn check(context: &mut Context) -> Result<(Vec<Event>, Work)> {
    let event = context.request.header_line_or("x-github-event", "");
    let signature = context.request.header_line_or("x-hub-signature-256", "");
    let secret = context.state.config.github_webhook_secret.expose();
    if !is_signed(secret, context.request.body(), &signature) {
        return Ok((Vec::new(), Work::HandOver(Unported::Signature)));
    }
    let Some(delivery) = Delivery::parse(&event, context.request.body()) else {
        return Ok((Vec::new(), Work::HandOver(Unported::Payload)));
    };
    let state = context.state.clone();
    let Some(region) = Region::new(&state.config) else {
        return Ok((delivery.events, Work::HandOver(Unported::Region)));
    };

    let db = context.platform_db()?;
    let local = work(&db, &region, &delivery).await.unwrap_or(Work::HandOver(Unported::Lookup));
    Ok((delivery.events, local))
}

fn is_signed(secret: &str, body: &[u8], signature: &str) -> bool {
    if secret.is_empty() {
        return false;
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(body);
    hash_equals(&format!("sha256={}", hex::encode(mac.finalize().into_bytes())), signature)
}
