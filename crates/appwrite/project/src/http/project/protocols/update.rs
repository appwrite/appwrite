use crate::http::project::inputs::{Enabled, Protocol};
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    protocol: param!("protocolId", Protocol, "Protocol name. Can be one of: rest, graphql, websocket"),
    enabled: param!("enabled", Enabled, "Protocol status."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/protocols/:protocolId",
    namespace: "project", aliases: &["/v1/project/protocols/:protocolId/status","/v1/projects/:projectId/api"],
    name: "updateProjectProtocol", sdk: "updateProtocol",
    scopes: &["project.write"],
    event: Some("protocols.[protocolId].update"),
    audit: Some(Audit { event: "project.protocols.[protocolId].update", resource: "project.protocols/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update project protocol",
    description: "Update properties of a specific protocol. Use this endpoint to enable or disable a protocol in your project. ",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { protocol, enabled } = params;

    let project = stored::change(ctx, "apis", |entries| {
        entries.set(protocol.key.as_str().into(), enabled.into());
    })
    .await?;
    ctx.event_param("protocolId", &protocol.id);

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
