use super::super::{Field, GROUPS};
use crate::model::Stage;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project::ONBOARDING;
use appwrite_core::platform::params::{Input, RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Audit, Context, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use serde_json::Value;
use utopia_http::Method;
use utopia_validators::object::Boolean;

struct Skip;

impl appwrite_core::platform::params::Parameter for Skip {
    fn metadata(&self) -> Value {
        Field::Flag(true).metadata()
    }
}

impl Input for Skip {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(context.optional(name, Value::Bool(true), &Boolean::STRICT)?.as_bool().unwrap_or(true))
    }
}

params! { Params {
    project: param!("projectId", Uid, "Project unique ID."),
    stage: param!("stageId", RequiredText(128), "SDK method key (namespace.method)."),
    skip: param!("skip", Skip, "Mark the stage as skipped."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/projects/:projectId/stages/:stageId",
    namespace: "projects", name: "updateStage", sdk: "updateStage",
    scopes: &["stages.write"],
    audit: Some(Audit { event: "stages.update", resource: "project/{request.projectId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update stage",
    description: "/docs/references/projects/update-stage.md",
    group: "stages", auth: &["Admin"],
    params: Params, responses: &[(200, "stage")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.platform_db()?;
    let mut project = db.get_document("projects", &params.project, Vec::new(), false).await?;
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let method = ONBOARDING.iter().copied().find(|&method| method == params.stage).ok_or_else(|| {
        Error::with_message(ErrorType::GeneralArgumentInvalid, format!("Unknown SDK method: {}", params.stage))
    })?;
    if params.skip {
        project = ctx.skip_project_stage(project, method).await?;
    }
    let onboarding = project.json("onboarding");
    Ok(ctx.ok(&Stage::new(method, onboarding.as_ref())))
}
