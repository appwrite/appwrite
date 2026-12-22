use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::Value;
use utopia_http::{Method, StatusCode};

params! { Params {} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/ping",
    namespace: "ping", name: "getPing", sdk: "get",
    scopes: &["global"], groups: &[Group::Api, Group::General], labels: Labels::NONE,
    summary: "Test the connection between the Appwrite and the SDK.",
    description: "Send a ping to project as part of onboarding.",
    auth: &["Admin", "Key", "JWT", "Session"],
    params: Params, responses: &[ok!("any")],
    serve: Rust(action),
);

/// PHP records a project's first ping and sends the project in its event.
#[derive(Clone, Copy)]
struct FirstPing;

impl Reason for FirstPing {
    fn name(self) -> &'static str {
        "first-ping"
    }

    fn message(self) -> &'static str {
        "The first ping of a project is recorded by PHP."
    }
}

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    let project = ctx.project();
    if project.id.is_empty() || project.is_console() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }

    if !matches!(project.document.get("pingCount"), Some(Value::Int(count)) if *count > 0) {
        return Err(ctx.refuse(FirstPing));
    }

    Ok(Reply::with_body(StatusCode::OK, "text/plain; charset=UTF-8", "Pong!"))
}
