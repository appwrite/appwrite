use serde::Serialize;

use crate::{
    Result, Version,
    model::{
        Extensions, ExternalDocumentation, Info, Kind, Named, Operation, PathItem, Schema, SecurityRequirement,
        SecurityScheme, Server, Shared, Tag,
    },
    parser,
};

/// An OpenAPI document. 3.0 and 3.1 documents that describe the same API give
/// the same model.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Specification {
    /// The OpenAPI version, without its patch release.
    pub version: Version,
    /// The metadata of the API.
    pub info: Info,
    /// The servers that answer the API.
    pub servers: Vec<Shared<Server>>,
    /// The tags by name.
    pub tags: Named<Tag>,
    /// The paths, with their operations.
    pub paths: Named<PathItem>,
    /// The component schemas by name.
    pub schemas: Named<Shared<Schema>>,
    /// The ways to authenticate by name.
    pub security_schemes: Named<SecurityScheme>,
    /// The ways to authenticate an operation that lists none.
    pub security: Vec<Shared<SecurityRequirement>>,
    /// The `x-` keys.
    pub extensions: Extensions,
    /// The OpenAPI version as the document spells it.
    pub source_version: String,
    /// The JSON Schema dialect the document declares. It changes nothing in
    /// how schemas are read.
    pub json_schema_dialect: Option<String>,
    /// Further documentation.
    pub external_documentation: Option<ExternalDocumentation>,
}

impl Specification {
    /// Reads a JSON document.
    pub fn parse(json: &str) -> Result<Self> {
        parser::parse(json)
    }

    /// Follows a reference to a component schema, and the ones it leads to.
    /// Returns the last reference when it names no component or is circular.
    pub fn resolve_schema<'a>(&'a self, schema: &'a Shared<Schema>) -> &'a Shared<Schema> {
        let mut schema = schema;
        let mut visited: Vec<&Shared<Schema>> = Vec::new();
        while let Kind::Reference { reference } = &schema.kind {
            let Some(next) = self.component(reference) else { break };
            if visited.iter().any(|seen| Shared::ptr_eq(seen, next)) {
                break;
            }
            visited.push(next);
            schema = next;
        }
        schema
    }

    /// Every operation, in document order.
    pub fn operations(&self) -> impl Iterator<Item = &Shared<Operation>> {
        self.paths.values().flat_map(|path| path.operations.values())
    }

    /// The operations a tag groups.
    pub fn operations_by_tag(&self, tag: &str) -> impl Iterator<Item = &Shared<Operation>> {
        self.operations().filter(move |operation| operation.tags.iter().any(|name| name == tag))
    }

    fn component(&self, reference: &str) -> Option<&Shared<Schema>> {
        match parser::tokens(reference)?.as_slice() {
            [components, schemas, name] if components == "components" && schemas == "schemas" => self.schemas.get(name),
            _ => None,
        }
    }
}
