use appwrite_core::compute::Unavailable;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{ActionContext, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { Params {
    template_id: param!("templateId", RequiredText(128), "Template ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/templates/:templateId",
    namespace: "functions",
    name: "getTemplate",
    sdk: "getTemplate",
    scopes: &["public"],
    groups: GROUPS,
    labels: LABELS,
    summary: "Get function template",
    description: "Get a function template using ID. You can use template details in [createFunction](/docs/references/cloud/server-nodejs/functions#create) method.",
    group: "templates",
    auth: &["Admin"],
    params: Params,
    responses: &[ok!("templateFunction")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { template_id } = params;

    let Some(catalogs) = context.compute() else {
        return Err(context.refuse(Unavailable));
    };

    let template =
        catalogs.function_template(&template_id).ok_or_else(|| Error::new(ErrorType::FunctionTemplateNotFound))?;

    Ok(context.ok(&template))
}
