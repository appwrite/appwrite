use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, params, route};
use utopia_http::Method;

params! { spec Params {} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/ping",
    namespace: "ping", name: "getPing", sdk: "get",
    scopes: &["global"], groups: &[Group::Api, Group::General], labels: Labels::NONE,
    summary: "Test the connection between the Appwrite and the SDK.",
    description: "Send a ping to project as part of onboarding.",
    auth: &["Admin", "Key", "JWT", "Session"],
    params: Params, responses: &[ok!("any")],
    serve: Php,
);
