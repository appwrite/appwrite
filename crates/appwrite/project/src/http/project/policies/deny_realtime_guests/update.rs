use crate::http::project::inputs::Disabled;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    enabled: param!("enabled", Disabled, "Set whether or not to stop guests from subscribing to realtime channels."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-realtime-guests",
    namespace: "project",
    name: "updateProjectDenyRealtimeGuestsPolicy", sdk: "updateDenyRealtimeGuestsPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update deny realtime guests policy",
    description: "Configures if guests, connections without a signed-in user, may subscribe to realtime channels. When enabled, a guest can still connect and sign in over the connection, but cannot subscribe until it does.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let project = stored::change_policy(ctx, "deny-realtime-guests", |auths| {
        auths.set("realtimeGuests".into(), params.enabled.into());
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
