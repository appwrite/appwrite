use appwrite_core::console::resources::{ResourceKind, ResourceType};
use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{ActionContext, Group, Labels, Limit, Part, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use utopia_http::Method;

params! { Params {
    value: param!("value", RequiredText(256), "Resource value."),
    kind: param!("type", ResourceKind, "Resource type."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/resources",
    namespace: "console", name: "getResource", sdk: "getResource",
    scopes: &["projects.read"], groups: &[Group::Api, Group::Projects],
    labels: Labels {
        abuse: &[Limit::attempts(&[Part::ProjectId, Part::UserId, Part::Url], 120, 60)],
        ..Labels::NONE
    },
    summary: "Check resource ID availability", description: "Check if a resource ID is available.",
    auth: &["Admin"], params: Params, responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        value,
        kind,
    } = params;

    if !ctx.project().is_console() {
        return Err(Error::new(ErrorType::GeneralAccessForbidden));
    }

    match kind {
        ResourceType::Rules => ctx.check_rule_domain(&value).await?,
    }

    Ok(ctx.no_content())
}
