use appwrite_core::auth::jobs;
use appwrite_core::platform::{Context, Group, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, route};
use php_std::json::{self, Flags};
use serde_json::{Value, json};
use utopia_http::Method;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/jobs/event", namespace: "", name: "createJobEvent", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let body = context.request.body();
    let signature = context.request.header_line_or("x-signature-256", "");
    let config = &context.state.config;
    if !jobs::verify(body, &signature, config.jobs_secret.expose()) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid jobs signature."));
    }

    let mut event = match json::decode_value(body, json::DEFAULT_DEPTH, Flags::NONE) {
        Ok(event) => event,
        Err(json::Error::Unrepresentable) => return Err(Error::internal("Cannot encode jobs callback payload")),
        Err(_) => Value::Null,
    };
    let data = match event.get_mut("data").map(Value::take) {
        None | Some(Value::Null) => json!([]),
        Some(data @ (Value::Array(_) | Value::Object(_))) => data,
        Some(_) => return Err(Error::internal("Jobs callback data must be an array")),
    };
    let project = match text(data.pointer("/meta/projectId"))?.as_str() {
        "" => json!([]),
        id => json!({"$id": id}),
    };
    let mut payload = serde_json::Map::new();
    payload.insert("project".into(), project);
    payload.insert("id".into(), text(event.get("id"))?.into());
    payload.insert("event".into(), text(event.get("type"))?.into());
    payload.insert("data".into(), data);
    payload.insert("time".into(), text(event.get("time"))?.into());

    context.state.publisher.publish_required(&config.queue_jobs, &Value::Object(payload)).await?;
    Ok(context.no_content())
}

fn text(value: Option<&Value>) -> Result<String> {
    value.map_or_else(
        || Ok(String::new()),
        |value| php_std::value::to_string(value).ok_or_else(|| Error::internal("Jobs callback field must be a string")),
    )
}
