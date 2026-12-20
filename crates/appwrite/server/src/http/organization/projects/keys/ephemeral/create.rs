use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/organization/projects/:projectId/keys/ephemeral",
    namespace: "organization", name: "createEphemeralProjectKey", sdk: "createEphemeralProjectKey",
    scopes: &["organization.projects.keys.write", "keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create ephemeral project key",
    description: "Create a new ephemeral API key for a project in your organization. It's recommended to have multiple API keys with strict scopes for separate functions within your project.\n\nYou can also create a standard API key if you need a longer-lived key instead.",
    group: "keys", auth: AUTH, params: EphemeralKey, responses: &[(201, "ephemeralKey")],
    serve: Php,
);
