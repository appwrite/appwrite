use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Bird OAuth2 app. For example: oac_01m7sv000000000000008r9qt6"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Bird OAuth2 app. For example: D6XGgt0000000000000000000000000000000l7JvQ8"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/bird",
    namespace: "project",
    name: "updateProjectOAuth2Bird", sdk: "updateOAuth2Bird",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Bird",
    description: "Update the project OAuth2 Bird configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Bird")],
    serve: Php,
);
