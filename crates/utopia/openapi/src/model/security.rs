use serde::Serialize;

use super::{Extensions, Named, ParameterLocation};

/// One way to authenticate: every scheme it names is needed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecurityRequirement {
    /// The scopes needed of each scheme, by name.
    pub schemes: Named<Vec<String>>,
}

/// The kinds of security scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[expect(missing_docs, reason = "each variant is the scheme it names")]
pub enum SecuritySchemeType {
    #[serde(rename = "apiKey")]
    ApiKey,
    #[serde(rename = "http")]
    Http,
    #[serde(rename = "oauth2")]
    OAuth2,
    #[serde(rename = "openIdConnect")]
    OpenIdConnect,
    #[serde(rename = "mutualTLS")]
    MutualTls,
}

/// A way to authenticate that requirements refer to by name.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityScheme {
    /// The kind of scheme.
    #[serde(rename = "type")]
    pub kind: SecuritySchemeType,
    /// How to use it.
    pub description: String,
    /// The name of the parameter that carries an API key.
    pub name: Option<String>,
    /// Where an API key is sent.
    pub location: Option<ParameterLocation>,
    /// The HTTP scheme in lowercase, such as `bearer`.
    pub scheme: Option<String>,
    /// How a bearer token is formatted.
    pub bearer_format: Option<String>,
    /// The OAuth 2 flows by name.
    pub flows: Named<OAuthFlow>,
    /// Where OpenID Connect is configured.
    pub open_id_connect_url: Option<String>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// An OAuth 2 flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthFlow {
    /// Where a user authorizes.
    pub authorization_url: Option<String>,
    /// Where tokens are issued.
    pub token_url: Option<String>,
    /// Where tokens are refreshed.
    pub refresh_url: Option<String>,
    /// What each scope allows.
    pub scopes: Named<String>,
}
