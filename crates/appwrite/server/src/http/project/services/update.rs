use crate::http::project::*;

params! { spec Params {
    param!("serviceId", Field::Service, "Service name. Can be one of: account, avatars, databases, tablesdb, locale, health, project, storage, teams, users, vcs, sites, functions, proxy, graphql, migrations, messaging, advisor"),
    param!("enabled", Field::Enabled, "Service status."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/services/:serviceId",
    namespace: "project", aliases: &["/v1/project/services/:serviceId/status","/v1/projects/:projectId/service"],
    name: "updateProjectService", sdk: "updateService",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project service",
    description: "Update properties of a specific service. Use this endpoint to enable or disable a service in your project. ",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
