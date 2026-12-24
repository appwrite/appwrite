use crate::http::project::inputs::{Enabled, Service};
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    service: param!("serviceId", Service, "Service name. Can be one of: account, avatars, databases, tablesdb, locale, health, project, storage, teams, users, vcs, sites, functions, proxy, graphql, migrations, messaging, advisor"),
    enabled: param!("enabled", Enabled, "Service status."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/services/:serviceId",
    namespace: "project", aliases: &["/v1/project/services/:serviceId/status","/v1/projects/:projectId/service"],
    name: "updateProjectService", sdk: "updateService",
    scopes: &["project.write"],
    event: Some("services.[serviceId].update"),
    audit: Some(Audit { event: "project.services.[serviceId].update", resource: "project.services/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update project service",
    description: "Update properties of a specific service. Use this endpoint to enable or disable a service in your project. ",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { service, enabled } = params;

    let project = stored::change(ctx, "services", |entries| {
        entries.set(service.key.as_str().into(), enabled.into());
    })
    .await?;
    ctx.event_param("serviceId", &service.id);

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
