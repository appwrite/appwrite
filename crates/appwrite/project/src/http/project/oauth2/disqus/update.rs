use crate::http::project::*;

params! { spec Params {
    param!(
        "publicKey",
        Field::NullableText,
        "'Public Key, also known as API Key' of Disqus OAuth2 app. For example: cgegH70000000000000000000000000000000000000000000000000000Hr1nYX"
    ),
    param!(
        "secretKey",
        Field::ClientSecret,
        "'Secret Key, also known as API Secret' of Disqus OAuth2 app. For example: W7Bykj00000000000000000000000000000000000000000000000000003o43w9"
    ),
    param!(
        "enabled",
        Field::NullableFlag,
        "OAuth2 sign-in method status. Set to true to enable new session creation. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid."
    ),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/oauth2/disqus",
    namespace: "project",
    name: "updateProjectOAuth2Disqus", sdk: "updateOAuth2Disqus",
    scopes: &["project.oauth2.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project OAuth2 Disqus",
    description: "Update the project OAuth2 Disqus configuration.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2Disqus")],
    serve: Php,
);
