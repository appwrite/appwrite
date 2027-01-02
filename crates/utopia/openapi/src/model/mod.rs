//! The model a document is read into.

mod operation;
mod schema;
mod security;

use std::sync::Arc;

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Map, Value};

pub use operation::{
    Encoding, Example, Header, HttpMethod, MediaType, Operation, Parameter, ParameterLocation, PathItem, RequestBody,
    Response,
};
pub use schema::{
    AdditionalProperties, ArraySchema, CompositeSchema, Composition, Condition, ConditionalReference, Discriminator,
    Kind, NumericSchema, ObjectSchema, Schema, StringSchema,
};
pub use security::{OAuthFlow, SecurityRequirement, SecurityScheme, SecuritySchemeType};

/// The `x-` keys of an object, as the document spells them.
pub type Extensions = Map<String, Value>;

/// Values by name, in document order.
pub type Named<T> = IndexMap<String, T>;

/// A model shared between the places that hold it. [`Arc::ptr_eq`] tells
/// whether two places hold the same one.
pub type Shared<T> = Arc<T>;

/// The metadata of an API.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// The name of the API.
    pub title: String,
    /// What the API does.
    pub description: String,
    /// The version of the API, not of OpenAPI.
    pub version: String,
    /// The URL of the terms of service.
    pub terms_of_service: Option<String>,
    /// Who maintains the API.
    pub contact: Option<Contact>,
    /// The licence of the API.
    pub license: Option<License>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// Who maintains an API.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Contact {
    /// The name of the person or organization.
    pub name: String,
    /// Their URL.
    pub url: Option<String>,
    /// Their email address.
    pub email: Option<String>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// The licence of an API.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct License {
    /// The name of the licence.
    pub name: String,
    /// The URL of its text.
    pub url: Option<String>,
    /// Its SPDX expression.
    pub identifier: Option<String>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// A group of operations.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    /// The name operations refer to.
    pub name: String,
    /// What the operations have in common.
    pub description: String,
    /// Further documentation.
    pub external_documentation: Option<ExternalDocumentation>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// A link to documentation outside the document.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExternalDocumentation {
    /// Where it is.
    pub url: String,
    /// What it covers.
    pub description: String,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// A server that answers the API.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Server {
    /// Its URL, which may hold `{variables}`.
    pub url: String,
    /// What the server is for.
    pub description: String,
    /// The variables of the URL.
    pub variables: Named<ServerVariable>,
    /// The `x-` keys.
    pub extensions: Extensions,
}

/// A variable of a server URL.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ServerVariable {
    /// The value used when none is given.
    pub default: String,
    /// The values it may take, or none for any.
    #[serde(rename = "enum")]
    pub values: Vec<String>,
    /// What it selects.
    pub description: String,
    /// The `x-` keys.
    pub extensions: Extensions,
}
