use super::GROUPS;
use crate::unported::Unported;
use appwrite_core::platform::params::{Input, Parameter, RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Audit, Context, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use serde_json::{Value, json};
use utopia_database::Document;
use utopia_http::Method;
use utopia_validators::object::{Text, Url};

struct Optional(Field);

enum Field {
    Text(usize),
    Url,
}

impl Input for Optional {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        if context.param(name).is_none() {
            return Ok(None);
        }
        let value = match &self.0 {
            Field::Text(max) => context.optional_str(name, "", &Text::new(*max))?,
            Field::Url => context.optional_str(name, "", &Url::default())?,
        };
        Ok(Some(value.unwrap_or_default()))
    }
}

impl Parameter for Optional {
    fn metadata(&self) -> Value {
        match &self.0 {
            Field::Text(max) => json!({"validator":"Text","max":max,"default":"","optional":true}),
            Field::Url => json!({"validator":"URL","default":"","optional":true}),
        }
    }
}

params! { Params {
    project: param!("projectId", Uid, "Project unique ID."),
    name: param!("name", RequiredText(128), "Project name. Max length: 128 chars."),
    description: param!("description", Optional(Field::Text(256)), "Project description. Max length: 256 chars."),
    logo: param!("logo", Optional(Field::Text(1024)), "Project logo."),
    url: param!("url", Optional(Field::Url), "Project URL."),
    legal_name: param!("legalName", Optional(Field::Text(256)), "Project legal name. Max length: 256 chars."),
    legal_country: param!("legalCountry", Optional(Field::Text(256)), "Project legal country. Max length: 256 chars."),
    legal_state: param!("legalState", Optional(Field::Text(256)), "Project legal state. Max length: 256 chars."),
    legal_city: param!("legalCity", Optional(Field::Text(256)), "Project legal city. Max length: 256 chars."),
    legal_address: param!("legalAddress", Optional(Field::Text(256)), "Project legal address. Max length: 256 chars."),
    legal_tax_id: param!("legalTaxId", Optional(Field::Text(256)), "Project legal tax ID. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/projects/:projectId",
    namespace: "", name: "updateProject", sdk: "",
    scopes: &["projects.write"],
    audit: Some(Audit { event: "projects.update", resource: "project/{request.projectId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project", description: "", auth: &[],
    params: Params, responses: &[ok!("project")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    if ctx.render().before(1, 9, 5) {
        return Err(ctx.refuse(Unported::ProjectFormat));
    }
    let db = ctx.platform_db()?;
    let project = db.get_document("projects", &params.project, Vec::new(), false).await?;
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let mut changes = Document::default();
    for (field, value) in [
        ("description", params.description),
        ("logo", params.logo),
        ("url", params.url),
        ("legalName", params.legal_name),
        ("legalCountry", params.legal_country),
        ("legalState", params.legal_state),
        ("legalCity", params.legal_city),
        ("legalAddress", params.legal_address),
        ("legalTaxId", params.legal_tax_id),
    ] {
        if let Some(value) = value {
            changes.put(field, value.as_str().into());
        }
    }
    changes.put("name", params.name.as_str().into());
    changes.put("search", format!("{} {}", params.project, params.name).as_str().into());
    ctx.commit();
    let updated = db.update_document("projects", &params.project, changes).await?;
    ctx.forget_project_by_id(&db, &params.project).await?;
    Ok(ctx.ok(&ctx.project_answer(&updated)?))
}
