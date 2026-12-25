use crate::http::project::*;

params! { spec Params {
    param!("clientId", Field::NullableText, "'Client ID' of Linkedin OAuth2 app. For example: 770000000000dv"),
    param!(
        "primaryClientSecret",
        Field::ClientSecret,
        "'Primary Client Secret or Secondary Client Secret' of Linkedin OAuth2 app. For example: WPL_AP1.2Bf0000000000000./HtlYw=="
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/linkedin",
    namespace: "project",
    name: "updateProjectOAuth2Linkedin", sdk: "updateOAuth2Linkedin",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Linkedin",
    description: "Update the project OAuth2 Linkedin configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Linkedin")],
    serve: Php,
);
