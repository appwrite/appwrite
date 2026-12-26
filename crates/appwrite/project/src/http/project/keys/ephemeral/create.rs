use crate::http::project::*;

params! { spec Params {
    param!("scopes", Field::Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    param!("duration", Field::Duration, "Time in seconds before ephemeral key expires. Maximum duration is 3600 seconds."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/keys/ephemeral",
    namespace: "project", aliases: &["/v1/projects/:projectId/jwts"],
    name: "createEphemeralProjectKey", sdk: "createEphemeralKey",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create ephemeral project key",
    description: "Create a new ephemeral API key. It's recommended to have multiple API keys with strict scopes for separate functions within your project.\n\nYou can also create a standard API key if you need a longer-lived key instead.",
    group: "keys", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "ephemeralKey")],
    serve: Php,
);
