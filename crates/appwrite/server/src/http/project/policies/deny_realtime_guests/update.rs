use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Disabled, "Set whether or not to stop guests from subscribing to realtime channels."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-realtime-guests",
    namespace: "project",
    name: "updateProjectDenyRealtimeGuestsPolicy", sdk: "updateDenyRealtimeGuestsPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update deny realtime guests policy",
    description: "Configures if guests, connections without a signed-in user, may subscribe to realtime channels. When enabled, a guest can still connect and sign in over the connection, but cannot subscribe until it does.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
