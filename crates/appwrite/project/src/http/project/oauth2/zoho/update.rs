use crate::http::project::*;

params! { spec Params {
    param!(
        "clientId",
        Field::NullableText,
        "'Client ID' of Zoho OAuth2 app. For example: 1000.83C178000000000000000000RPNX0B"
    ),
    param!(
        "clientSecret",
        Field::ClientSecret,
        "'Client Secret' of Zoho OAuth2 app. For example: fb5cac000000000000000000000000000000a68f6e"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    param!(
        "prompt",
        Field::ZohoPrompt,
        "Array of Zoho OAuth2 prompt values. \"consent\" means: prompt the user for consent. Pass an empty array to use the Zoho default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/zoho",
    namespace: "project",
    name: "updateProjectOAuth2Zoho", sdk: "updateOAuth2Zoho",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Zoho",
    description: "Update the project OAuth2 Zoho configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Zoho")],
    serve: Php,
);
