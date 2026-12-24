use crate::http::project::inputs::{AuthMethod, Enabled};
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    method: param!("methodId", AuthMethod, "Auth Method ID. Possible values: email-password,magic-url,email-otp,anonymous,invites,jwt,phone,passkey,qr"),
    enabled: param!("enabled", Enabled, "Auth method status."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/auth-methods/:methodId",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/:methodId"],
    name: "updateProjectAuthMethod", sdk: "updateAuthMethod",
    scopes: &["project.write"],
    event: Some("authMethod.[methodId].update"),
    audit: Some(Audit { event: "project.authMethods.[methodId].update", resource: "project.authMethods/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update project auth method status",
    description: "Update properties of a specific auth method. Use this endpoint to enable or disable a method in your project. ",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { method, enabled } = params;

    let project = stored::change(ctx, "auths", |entries| {
        entries.set(method.key.as_str().into(), enabled.into());
    })
    .await?;
    ctx.event_param("methodId", &method.id);

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
