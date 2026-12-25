use crate::http::project::*;

params! { spec Params {
    param!("protocolId", Field::Protocol, "Protocol name. Can be one of: rest, graphql, websocket"),
    param!("enabled", Field::Enabled, "Protocol status."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/protocols/:protocolId",
    namespace: "project", aliases: &["/v1/project/protocols/:protocolId/status","/v1/projects/:projectId/api"],
    name: "updateProjectProtocol", sdk: "updateProtocol",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project protocol",
    description: "Update properties of a specific protocol. Use this endpoint to enable or disable a protocol in your project. ",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
