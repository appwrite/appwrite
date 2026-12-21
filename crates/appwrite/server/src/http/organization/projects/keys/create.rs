use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/organization/projects/:projectId/keys",
    namespace: "organization", name: "createProjectKey", sdk: "createProjectKey",
    scopes: &["organization.projects.keys.write", "keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project key",
    description: "Create a new API key for a project in your organization. It's recommended to have multiple API keys with strict scopes for separate functions within your project.\n\nYou can also create an ephemeral API key if you need a short-lived key instead.",
    group: "keys", auth: ORG_AUTH, params: CreateKey, responses: &[(201, "key")],
    serve: Php,
);
