use super::{AUTH, GROUPS};
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter, RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

pub struct Name;

impl Parameter for Name {
    fn metadata(&self) -> Value {
        json!({"default":null,"validator":"Text","max":128})
    }
}

impl Input for Name {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        RequiredText(128).read(context, name)
    }
}

params! { Params {
    id: param!("projectId", Uid, "Project unique ID."),
    name: param!("name", Name, "Project name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/organization/projects/:projectId",
    namespace: "organization", name: "updateOrganizationProject", sdk: "updateProject",
    scopes: &["projects.write"], audit: Some(Audit { event: "projects.update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update organization project",
    description: "Update a project by its unique ID.",
    group: "projects", auth: AUTH, params: Params, responses: &[ok!("project")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    super::rename(ctx, &params.id, &params.name, |_| true).await
}
