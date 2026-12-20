use crate::http::console::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/oauth2-providers",
    namespace: "console", name: "listOAuth2Providers", sdk: "listOAuth2Providers",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    summary: "List OAuth2 providers",
    description: "List all OAuth2 providers supported by the Appwrite server, along with the parameters required to configure each provider. The response excludes mock providers but includes sandbox providers.",
    group: "console", auth: &["Admin"], params: ListOAuth2Providers, responses: &[ok!("consoleOAuth2ProviderList")],
    serve: Php,
);
