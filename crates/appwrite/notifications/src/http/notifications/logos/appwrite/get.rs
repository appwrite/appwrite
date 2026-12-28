use appwrite_core::auth::jwt;
use appwrite_core::database::Project;
use appwrite_core::database::documents::{self, Attributes};
use utopia_database::datetime::now;
use utopia_http::StatusCode;
use utopia_validators::object::{Text, WhiteList};

use crate::http::notifications::*;

const LOGO: &str = include_str!("logo.svg");
const PURPOSE: &str = "notification_track";
/// A week, as the emails' tokens are signed.
const LIFETIME: i64 = 60 * 60 * 24 * 7;

struct Token;
impl Input for Token {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(2048, 0))?.unwrap_or_default())
    }
}
impl Parameter for Token {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","max":2048,"min":0,"default":"","optional":true})
    }
}

const THEMES: &[&str] = &["system", "light", "dark"];

struct Theme;
impl Input for Theme {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "system", &WhiteList::new(THEMES))?.unwrap_or_default())
    }
}
impl Parameter for Theme {
    fn metadata(&self) -> Value {
        json!({"validator":"WhiteList","strict":false,"values":THEMES,"default":"system","optional":true})
    }
}

params! { Params {
    jwt: param!("jwt", Token, "Tracking token."),
    theme: param!("theme", Theme, "Logo color theme."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/notifications/logos/appwrite",
    namespace: "notifications", name: "getNotificationLogo", sdk: "getLogo",
    scopes: &["public"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get notification logo",
    description: "/docs/references/notifications/get-logo.md",
    group: "logos", auth: &[], method_type: "location", content_type: "image/svg+xml",
    params: Params, responses: &[ok!("none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { jwt, theme } = params;

    // Always return the logo and avoid exposing token validity. A shadow records no view.
    if !jwt.is_empty() && !ctx.is_shadow() {
        let _ = track(ctx, &jwt).await;
    }

    let mut reply = Reply::with_body(StatusCode::OK, "image/svg+xml", render(&theme));
    reply.add("cache-control", "no-store");
    Ok(reply)
}

/// Marks the notification a valid token names as read, and audits the view.
async fn track(ctx: &ActionContext<'_>, token: &str) -> Result<()> {
    let secret = ctx.config().notifications_tracking_secret.expose();
    if secret.is_empty() {
        return Ok(());
    }
    let Ok(claims) = jwt::decode(secret, token, LIFETIME) else { return Ok(()) };
    let claim = |name: &str| claims.get(name).filter(|value| !value.is_null()).map(text);
    let (Some(message), Some(recipient), Some(channel), Some(project)) =
        (claim("messageId"), claim("recipientHash"), claim("channel"), claim("projectId"))
    else {
        return Ok(());
    };
    if claims.get("purpose").and_then(Value::as_str) != Some(PURPOSE) {
        return Ok(());
    }

    let db = ctx.platform_db()?;
    let authorization = db.authorization();
    let queries = vec![
        Query::equal("messageId", [message.as_str()]),
        Query::equal("channel", [channel.as_str()]),
        Query::equal("recipientHash", [recipient.as_str()]),
    ];
    let notification = authorization.skip(db.find_one(NOTIFICATIONS, queries)).await?;
    if notification.is_empty()
        || notification.string("projectId") != Some(project)
        || claim("projectInternalId").is_some_and(|id| notification.string("projectInternalId") != Some(id))
    {
        return Ok(());
    }

    let seen = now();
    let mut updates = Document::default();
    updates.put("read", true.into());
    updates.put("lastSeen", seen.as_str().into());
    if notification.datetime("firstSeen").is_none() {
        updates.put("firstSeen", seen.as_str().into());
    }
    let updated = authorization.skip(db.update_document(NOTIFICATIONS, notification.id(), updates)).await?;
    let id = notification.string_or_empty("projectId");
    let project = authorization.skip(documents::get::<Project>(&db, "projects", &id)).await?;

    let actor = [
        ("$id", updated.string_or_empty("resourceId")),
        ("$sequence", updated.string_or_empty("resourceInternalId")),
        ("type", "hidden".to_owned()),
    ];
    let actor =
        actor.into_iter().filter(|(_, value)| !value.is_empty()).map(|(key, value)| (key.to_owned(), value.into()));
    let project =
        project.map_or_else(|| json!({"$id": "console", "$sequence": "console"}), |project| project.message_payload());
    let resource = format!("notification/{}", updated.id());
    ctx.audit("notification.view", &resource, &project, &Value::Object(actor.collect())).await;

    Ok(())
}

/// A claim as PHP casts it to a string.
fn text(claim: &Value) -> String {
    php_std::value::to_string(claim).unwrap_or_default()
}

fn render(theme: &str) -> String {
    let style = match theme {
        "light" => ".wordmark { fill: #19191C; }",
        "dark" => ".wordmark { fill: #F5F5F7; }",
        _ => ".wordmark { fill: #19191C; } @media (prefers-color-scheme: dark) { .wordmark { fill: #F5F5F7; } }",
    };
    LOGO.trim_end().replace("{style}", style)
}
