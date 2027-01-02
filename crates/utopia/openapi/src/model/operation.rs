use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;

use super::{Extensions, ExternalDocumentation, Named, Schema, SecurityRequirement, Server, Shared};

/// The HTTP methods a path can answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
#[expect(missing_docs, reason = "each variant is the method it names")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
    Trace,
}

impl HttpMethod {
    /// Every method, in the order the operations of a path are read.
    pub const ALL: [Self; 8] =
        [Self::Get, Self::Post, Self::Put, Self::Patch, Self::Delete, Self::Head, Self::Options, Self::Trace];

    /// The method in lowercase, as a document spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Post => "post",
            Self::Put => "put",
            Self::Patch => "patch",
            Self::Delete => "delete",
            Self::Head => "head",
            Self::Options => "options",
            Self::Trace => "trace",
        }
    }
}

/// A path and the operations it answers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PathItem {
    /// The path, with `{parameters}`.
    pub path: String,
    /// The operations by method.
    pub operations: IndexMap<HttpMethod, Shared<Operation>>,
    /// The parameters every operation inherits.
    pub parameters: Vec<Shared<Parameter>>,
    /// A short description.
    pub summary: String,
    /// A long description.
    pub description: String,
    /// The servers that answer this path.
    pub servers: Vec<Shared<Server>>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// One method of one path.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    /// The `operationId`, or empty.
    pub id: String,
    /// The method.
    pub method: HttpMethod,
    /// The path.
    pub path: String,
    /// The names of the tags that group it.
    pub tags: Vec<String>,
    /// A short description.
    pub summary: String,
    /// A long description.
    pub description: String,
    /// Whether callers should stop using it.
    pub deprecated: bool,
    /// Its parameters, those of the path included.
    pub parameters: Vec<Shared<Parameter>>,
    /// The body it reads.
    pub request_body: Option<RequestBody>,
    /// The responses by status code, or `default`.
    pub responses: Named<Response>,
    /// The ways to authenticate: any one of them is enough.
    pub security: Vec<Shared<SecurityRequirement>>,
    /// The servers that answer it.
    pub servers: Vec<Shared<Server>>,
    /// Further documentation.
    pub external_documentation: Option<ExternalDocumentation>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

impl Operation {
    /// The security schemes named in any alternative, in first-seen order.
    /// Alternatives are not combined: read [`Operation::security`] for what a
    /// request needs.
    pub fn accepted_security_scheme_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for name in self.security.iter().flat_map(|requirement| requirement.schemes.keys()) {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        names
    }

    /// The security schemes named in every alternative, in first-seen order.
    /// An anonymous alternative leaves none.
    pub fn required_security_scheme_names(&self) -> Vec<&str> {
        let Some(first) = self.security.first() else { return Vec::new() };
        first
            .schemes
            .keys()
            .filter(|name| self.security.iter().all(|requirement| requirement.schemes.contains_key(*name)))
            .map(String::as_str)
            .collect()
    }
}

/// Where a parameter is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
#[expect(missing_docs, reason = "each variant is the location it names")]
pub enum ParameterLocation {
    Path,
    Query,
    Header,
    Cookie,
}

impl ParameterLocation {
    pub(crate) fn from_document(location: &str) -> Option<Self> {
        match location {
            "path" => Some(Self::Path),
            "query" => Some(Self::Query),
            "header" => Some(Self::Header),
            "cookie" => Some(Self::Cookie),
            _ => None,
        }
    }
}

/// A parameter outside the body.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parameter {
    /// Its name.
    pub name: String,
    /// Where it is sent.
    pub location: ParameterLocation,
    /// What it does.
    pub description: String,
    /// Whether a request must send it.
    pub required: bool,
    /// Whether callers should stop sending it.
    pub deprecated: bool,
    /// Whether it may be sent empty.
    pub allow_empty_value: bool,
    /// The values it takes.
    pub schema: Option<Shared<Schema>>,
    /// The values it takes by media type, instead of a schema.
    pub content: Named<MediaType>,
    /// How the value is serialized.
    pub style: Option<String>,
    /// Whether lists and objects become one parameter per item.
    pub explode: Option<bool>,
    /// Whether reserved characters are sent as they are.
    pub allow_reserved: bool,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// The body of a request.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RequestBody {
    /// What it holds.
    pub description: String,
    /// Whether a request must send it.
    pub required: bool,
    /// Its content by media type.
    pub content: Named<MediaType>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// A response of an operation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Response {
    /// When it is sent.
    pub description: String,
    /// Its headers by name.
    pub headers: Named<Shared<Header>>,
    /// Its content by media type.
    pub content: Named<MediaType>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// Content of one media type.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MediaType {
    /// The values it takes.
    pub schema: Option<Shared<Schema>>,
    /// An example value, or null.
    pub example: Value,
    /// Examples by name.
    pub examples: Named<Example>,
    /// How each property is encoded.
    pub encoding: Named<Encoding>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// An example value.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Example {
    /// A short description.
    pub summary: String,
    /// A long description.
    pub description: String,
    /// The value, or null.
    pub value: Value,
    /// Where the value is, when it is not in the document.
    pub external_value: Option<String>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// How a property of a body is encoded.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Encoding {
    /// Its media type.
    pub content_type: Option<String>,
    /// Its headers by name.
    pub headers: Named<Shared<Header>>,
    /// How the value is serialized.
    pub style: Option<String>,
    /// Whether lists and objects become one parameter per item.
    pub explode: Option<bool>,
    /// Whether reserved characters are sent as they are.
    pub allow_reserved: bool,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// A header of a response or an encoding.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Header {
    /// What it holds.
    pub description: String,
    /// Whether it is always sent.
    pub required: bool,
    /// Whether callers should stop reading it.
    pub deprecated: bool,
    /// The values it takes.
    pub schema: Option<Shared<Schema>>,
    /// The values it takes by media type, instead of a schema.
    pub content: Named<MediaType>,
    /// How the value is serialized.
    pub style: Option<String>,
    /// Whether lists and objects become one value per item.
    pub explode: Option<bool>,
    /// The `x-` keys.
    pub extensions: Extensions,
}
