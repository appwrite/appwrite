use crate::http::project::*;

params! { spec Params {
    param!(
        "customerKey",
        Field::NullableText,
        "'Consumer Key' of Salesforce OAuth2 app. For example: 3MVG9I0000000000000000000000000000000000000000000000000000000000000000000000000C5Aejq"
    ),
    param!(
        "customerSecret",
        Field::ClientSecret,
        "'Consumer Secret' of Salesforce OAuth2 app. For example: 3w000000000000e2"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
    param!(
        "prompt",
        Field::SalesforcePrompt,
        "Array of Salesforce OAuth2 prompt values. \"login\" means: prompt the user to re-authenticate. \"consent\" means: prompt the user for consent. Pass an empty array to use the Salesforce default."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/salesforce",
    namespace: "project",
    name: "updateProjectOAuth2Salesforce", sdk: "updateOAuth2Salesforce",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Salesforce",
    description: "Update the project OAuth2 Salesforce configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Salesforce")],
    serve: Php,
);
