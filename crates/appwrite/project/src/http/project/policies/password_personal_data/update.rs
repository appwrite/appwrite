use crate::http::project::inputs::{DenyList, Enabled};
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::database::documents;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    enabled: param!("enabled", Enabled, "Toggle password personal data policy. Set to true if you want to block passwords including user's personal data, or false to allow it. When changing this policy, existing passwords remain valid."),
    deny_list: param!("denyList", DenyList, "Custom blocked values using case-insensitive substring matching. Up to 100 entries of 1 to 256 characters. Omit or pass null to preserve, an array to replace, or [] to clear. Combined authentication settings must fit within 16,384 characters."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-personal-data",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/personal-data"],
    name: "updateProjectPasswordPersonalDataPolicy", sdk: "updatePasswordPersonalDataPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update password personal data policy",
    description: "Updating this policy allows you to control if password strength is checked against personal data. When enabled, and user sets or changes their password, the password must not contain user ID, name, email or phone number.\n\nCustom denyList entries use case-insensitive substring matching and apply only while this policy is enabled. Omit denyList or pass null to preserve it, pass an array to replace it, or pass [] to clear it. Entries are stored without trimming or deduplication. Existing passwords remain valid for sign-in and password confirmation. The combined serialized project authentication configuration must fit within 16,384 characters, even when each list meets its entry limits.\nPassword recovery also checks the recovered user profile, closing the previous gap in profile-based personal-data validation.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { enabled, deny_list } = params;

    let project = stored::change_policy(ctx, "password-personal-data", |auths| {
        auths.set("personalDataCheck".into(), enabled.into());
        if let Some(deny_list) = &deny_list {
            auths.set("personalDataDenyList".into(), documents::strings(deny_list));
        }
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
