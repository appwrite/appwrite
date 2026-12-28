use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of FusionAuth OAuth2 app. For example: b2222c00-0000-0000-0000-000000862097"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of FusionAuth OAuth2 app. For example: Jx4s0C0000000000000000000000000000000wGqLsc"
    ),
    param!("endpoint", Field::NullableText, "Domain of FusionAuth instance. For example: example.fusionauth.io"),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/fusionauth",
    namespace: "project",
    name: "updateProjectOAuth2FusionAuth", sdk: "updateOAuth2FusionAuth",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 FusionAuth",
    description: "Update the project OAuth2 FusionAuth configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2FusionAuth")],
    serve: Php,
);
