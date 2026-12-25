use crate::http::proxy::{AUTH, GROUPS};
use crate::model::{Rule, belongs_to_project};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    rule_id: param!("ruleId", ProjectUid, "Rule ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/proxy/rules/:ruleId",
    namespace: "proxy", name: "getRule", sdk: "getRule",
    scopes: &["rules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get rule",
    description: "Get a proxy rule by its unique ID.",
    group: "rules", auth: AUTH, params: Params, responses: &[ok!("proxyRule")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.platform_db()?;
    let authorization = db.authorization();
    let project = &ctx.project().sequence;

    // Platform rules are shared by all projects. Check ownership before
    // using the certificate reference or exposing any part of the rule.
    let rule = authorization.skip(db.get_document("rules", &params.rule_id, Vec::new(), false)).await?;
    if !belongs_to_project(&rule, project) {
        return Err(Error::new(ErrorType::RuleNotFound));
    }

    let model = Rule::with_certificate(&db, &rule, ctx.rule_attributes()).await?;

    Ok(ctx.ok(&model.render(ctx.render())))
}
