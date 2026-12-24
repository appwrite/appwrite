use crate::http::project::*;

params! { spec Params {
    param!("keyId", Field::PlatformId, "Key ID."),
    param!("name", Field::Name, "Key name. Max length: 128 chars."),
    param!("scopes", Field::Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    param!("expire", Field::Expiry, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Use null for unlimited expiration."),
    param!("description", Field::UpdatedDescription, "Optional description for the key."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/keys/:keyId",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys/:keyId"],
    name: "updateProjectKey", sdk: "updateKey",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project key",
    description: "Update a key by its unique ID. Use this endpoint to update the name, scopes, or expiration time of an API key.",
    group: "keys", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("key")],
    serve: Php,
);
