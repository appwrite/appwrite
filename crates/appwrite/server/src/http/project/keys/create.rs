use crate::http::project::*;

params! { spec Params {
    param!("keyId", Field::CustomId, "Key ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::Name, "Key name. Max length: 128 chars."),
    param!("scopes", Field::Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    param!("expire", Field::Expiry, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Use null for unlimited expiration."),
    param!("description", Field::Description, "Optional description for the key."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/keys",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys"],
    name: "createProjectKey", sdk: "createKey",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project key",
    description: "Create a new API key. It's recommended to have multiple API keys with strict scopes for separate functions within your project.\n\nYou can also create an ephemeral API key if you need a short-lived key instead.",
    group: "keys", auth: &["Admin"],
    params: Params, responses: &[(201, "key")],
    serve: Php,
);
