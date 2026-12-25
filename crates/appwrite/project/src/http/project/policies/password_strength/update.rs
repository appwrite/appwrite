use crate::http::project::inputs::{OptionalFlag, OptionalSize};
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Policy;
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::Value;

params! { Params {
    min: param!("min", OptionalSize(8, 256), "Minimum password length. Value must be between 8 and 256. Default is 8."),
    uppercase: param!("uppercase", OptionalFlag, "Whether passwords must include at least one uppercase letter."),
    lowercase: param!("lowercase", OptionalFlag, "Whether passwords must include at least one lowercase letter."),
    number: param!("number", OptionalFlag, "Whether passwords must include at least one number."),
    symbols: param!("symbols", OptionalFlag, "Whether passwords must include at least one symbol."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-strength",
    namespace: "project",
    name: "updateProjectPasswordStrengthPolicy", sdk: "updatePasswordStrengthPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update password strength policy",
    description: "Update the password strength requirements for users in the project.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("policyPasswordStrength")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { min, uppercase, lowercase, number, symbols } = params;

    let given = [
        ("min", min.map(Value::from)),
        ("uppercase", uppercase.map(Value::from)),
        ("lowercase", lowercase.map(Value::from)),
        ("number", number.map(Value::from)),
        ("symbols", symbols.map(Value::from)),
    ];
    let project = stored::change_policy(ctx, "password-strength", |auths| {
        stored::merge(
            auths,
            "passwordStrength",
            &[
                ("min", 8.into()),
                ("uppercase", false.into()),
                ("lowercase", false.into()),
                ("number", false.into()),
                ("symbols", false.into()),
            ],
            &given,
        );
    })
    .await?;
    let auths = project.json("auths").unwrap_or_default();

    Ok(ctx.ok(&Policy::password_strength(auths.get("passwordStrength"))))
}
