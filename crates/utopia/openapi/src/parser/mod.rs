mod reference;
mod schema;
mod value;

use std::collections::HashMap;

use php_std::json::{DEFAULT_DEPTH, Flags, decode_value};
use serde_json::{Map, Value};

pub(crate) use reference::tokens;
use value::{
    any, extensions, flag, list, object, optional_flag, optional_list, optional_object, optional_string, present,
    required_string, string, strings, text,
};

use crate::{
    Error, Result, Specification, Version,
    error::invalid,
    model::{
        Contact, Encoding, Example, ExternalDocumentation, Header, HttpMethod, Info, License, MediaType, Named,
        OAuthFlow, Operation, Parameter, ParameterLocation, PathItem, RequestBody, Response, SecurityRequirement,
        SecurityScheme, SecuritySchemeType, Server, ServerVariable, Shared, Tag,
    },
};

type Object = Map<String, Value>;

pub(crate) fn parse(json: &str) -> Result<Specification> {
    let document = decode_value(json.as_bytes(), DEFAULT_DEPTH, Flags::NONE)
        .map_err(|error| Error::Json(error.message().to_owned()))?;
    let document = match &document {
        Value::Object(document) => document,
        Value::Array(list) if list.is_empty() => return invalid("Missing 'openapi' version field"),
        _ => return invalid("The OpenAPI document root must be an object"),
    };

    let source_version = match (document.get("swagger"), document.get("openapi")) {
        (Some(version), _) => return Err(Error::UnsupportedVersion(string(version))),
        (None, Some(Value::String(version))) => version,
        (None, Some(_)) => return invalid("The 'openapi' version must be a string"),
        (None, None) => return invalid("Missing 'openapi' version field"),
    };
    let version = Version::from_document(source_version)?;
    let schemas = schema::Reader::new(version);
    Reader { document, version, schemas, headers: HashMap::new(), expanding: Vec::new() }.read(source_version)
}

struct Reader<'a> {
    document: &'a Object,
    version: Version,
    schemas: schema::Reader,
    /// Headers reached through a `$ref`, read once and shared.
    headers: HashMap<String, Shared<Header>>,
    /// The header references being read, to find one that holds itself.
    expanding: Vec<String>,
}

/// What the operations of a path take from it.
struct Inherited<'a> {
    path: &'a str,
    parameters: &'a [Shared<Parameter>],
    security: &'a [Shared<SecurityRequirement>],
    servers: &'a [Shared<Server>],
}

impl<'a> Reader<'a> {
    fn read(mut self, source_version: &str) -> Result<Specification> {
        let document = self.document;
        let security = optional_list(document, "security", "#/security").and_then(|raw| security(raw, "#/security"))?;
        let servers = optional_list(document, "servers", "#/servers").and_then(|raw| servers(raw, "#/servers"))?;
        let components = optional_object(document, "components", "#/components")?;

        let schemas = optional_object(components, "schemas", "#/components/schemas")?
            .iter()
            .map(|(name, raw)| Ok((name.clone(), self.schemas.read(raw, &format!("#/components/schemas/{name}"))?)))
            .collect::<Result<_>>()?;
        let security_schemes = optional_object(components, "securitySchemes", "#/components/securitySchemes")?
            .iter()
            .map(|(name, raw)| {
                let location = format!("#/components/securitySchemes/{name}");
                let data = self.resolve(raw, &location)?;
                Ok((name.clone(), self.security_scheme(data, &location)?))
            })
            .collect::<Result<_>>()?;

        Ok(Specification {
            version: self.version,
            info: info(document)?,
            tags: tags(document)?,
            paths: self.paths(&security, &servers)?,
            servers,
            schemas,
            security_schemes,
            security,
            extensions: extensions(document),
            source_version: source_version.to_owned(),
            json_schema_dialect: optional_string(document, "jsonSchemaDialect")?,
            external_documentation: external_documentation(document, "#")?,
        })
    }

    fn paths(
        &mut self,
        security: &[Shared<SecurityRequirement>],
        root_servers: &[Shared<Server>],
    ) -> Result<Named<PathItem>> {
        let mut paths = Named::new();
        for (path, raw) in optional_object(self.document, "paths", "#/paths")? {
            let location = format!("#/paths/{}", path.replace('~', "~0").replace('/', "~1"));
            let data = self.resolve(raw, &location)?;
            let parameters = self.parameters(data, &location)?;
            let servers = own_servers(data, &location, root_servers)?;
            let inherited = Inherited { path, parameters: &parameters, security, servers: &servers };

            let mut operations = indexmap::IndexMap::new();
            for method in HttpMethod::ALL {
                if let Some(raw) = data.get(method.as_str()) {
                    let location = format!("{location}/{}", method.as_str());
                    operations.insert(method, Shared::new(self.operation(method, raw, &inherited, &location)?));
                }
            }
            paths.insert(
                path.clone(),
                PathItem {
                    path: path.clone(),
                    operations,
                    summary: text(data, "summary")?,
                    description: text(data, "description")?,
                    extensions: extensions(data),
                    parameters,
                    servers,
                },
            );
        }
        Ok(paths)
    }

    fn operation(
        &mut self,
        method: HttpMethod,
        raw: &'a Value,
        inherited: &Inherited<'_>,
        location: &str,
    ) -> Result<Operation> {
        let data = object(Some(raw), location)?;
        let mut parameters = inherited.parameters.to_vec();
        for parameter in self.parameters(data, location)? {
            let same = |other: &Shared<Parameter>| other.location == parameter.location && other.name == parameter.name;
            match parameters.iter().rposition(same) {
                Some(index) => parameters[index] = parameter,
                None => parameters.push(parameter),
            }
        }

        let request_body = match data.get("requestBody") {
            None => None,
            Some(raw) => {
                let location = format!("{location}/requestBody");
                let value = self.resolve(raw, &location)?;
                Some(RequestBody {
                    description: text(value, "description")?,
                    required: flag(value, "required"),
                    content: self.content(value, &location)?,
                    extensions: extensions(value),
                })
            }
        };

        let mut responses = Named::new();
        for (status, raw) in object(data.get("responses"), &format!("{location}/responses"))? {
            let location = format!("{location}/responses/{status}");
            let value = self.resolve(raw, &location)?;
            let response = Response {
                description: required_string(value, "description", &location)?,
                headers: self.headers(value, &location)?,
                content: self.content(value, &location)?,
                extensions: extensions(value),
            };
            responses.insert(status.clone(), response);
        }

        Ok(Operation {
            id: text(data, "operationId")?,
            method,
            path: inherited.path.to_owned(),
            tags: strings(optional_list(data, "tags", &format!("{location}/tags"))?),
            summary: text(data, "summary")?,
            description: text(data, "description")?,
            deprecated: flag(data, "deprecated"),
            parameters,
            request_body,
            responses,
            security: match data.get("security") {
                None => inherited.security.to_vec(),
                Some(raw) => {
                    let location = format!("{location}/security");
                    security(list(raw, &location)?, &location)?
                }
            },
            servers: own_servers(data, location, inherited.servers)?,
            external_documentation: external_documentation(data, location)?,
            extensions: extensions(data),
        })
    }

    fn parameters(&mut self, data: &'a Object, location: &str) -> Result<Vec<Shared<Parameter>>> {
        let location = format!("{location}/parameters");
        let mut parameters = Vec::new();
        for (index, raw) in optional_list(data, "parameters", &location)?.iter().enumerate() {
            let location = format!("{location}/{index}");
            let data = self.resolve(raw, &location)?;
            let sent_in = required_string(data, "in", &location)?;
            let Some(sent_in) = ParameterLocation::from_document(&sent_in) else {
                return invalid(format!("Unsupported parameter location '{sent_in}' at {location}/in"));
            };
            let required = flag(data, "required");
            if sent_in == ParameterLocation::Path && !required {
                return invalid(format!("Path parameter must be required at {location}"));
            }
            parameters.push(Shared::new(Parameter {
                name: required_string(data, "name", &location)?,
                location: sent_in,
                description: text(data, "description")?,
                required,
                deprecated: flag(data, "deprecated"),
                allow_empty_value: flag(data, "allowEmptyValue"),
                schema: self.schemas.field(data, "schema", &location)?,
                content: self.content(data, &location)?,
                style: optional_string(data, "style")?,
                explode: optional_flag(data, "explode"),
                allow_reserved: flag(data, "allowReserved"),
                extensions: extensions(data),
            }));
        }
        Ok(parameters)
    }

    fn content(&mut self, data: &'a Object, location: &str) -> Result<Named<MediaType>> {
        let location = format!("{location}/content");
        let mut content = Named::new();
        for (name, raw) in optional_object(data, "content", &location)? {
            let location = format!("{location}/{name}");
            let data = object(Some(raw), &location)?;

            let mut examples = Named::new();
            let examples_location = format!("{location}/examples");
            for (name, raw) in optional_object(data, "examples", &examples_location)? {
                let example = self.resolve(raw, &format!("{examples_location}/{name}"))?;
                let example = Example {
                    summary: text(example, "summary")?,
                    description: text(example, "description")?,
                    value: any(example, "value"),
                    external_value: optional_string(example, "externalValue")?,
                    extensions: extensions(example),
                };
                examples.insert(name.clone(), example);
            }

            let mut encoding = Named::new();
            let encoding_location = format!("{location}/encoding");
            for (property, raw) in optional_object(data, "encoding", &encoding_location)? {
                let location = format!("{encoding_location}/{property}");
                let value = object(Some(raw), &location)?;
                let property_encoding = Encoding {
                    content_type: optional_string(value, "contentType")?,
                    headers: self.headers(value, &location)?,
                    style: optional_string(value, "style")?,
                    explode: optional_flag(value, "explode"),
                    allow_reserved: flag(value, "allowReserved"),
                    extensions: extensions(value),
                };
                encoding.insert(property.clone(), property_encoding);
            }

            let media_type = MediaType {
                schema: self.schemas.field(data, "schema", &location)?,
                example: any(data, "example"),
                examples,
                encoding,
                extensions: extensions(data),
            };
            content.insert(name.clone(), media_type);
        }
        Ok(content)
    }

    fn headers(&mut self, data: &'a Object, location: &str) -> Result<Named<Shared<Header>>> {
        let location = format!("{location}/headers");
        let mut headers = Named::new();
        for (name, raw) in optional_object(data, "headers", &location)? {
            headers.insert(name.clone(), self.header(raw, &format!("{location}/{name}"))?);
        }
        Ok(headers)
    }

    /// A header may hold content whose encodings hold headers, so one reached
    /// through a `$ref` can lead back to itself.
    fn header(&mut self, raw: &'a Value, location: &str) -> Result<Shared<Header>> {
        let Some(Value::String(reference)) = raw.get("$ref") else {
            return self.build_header(raw, location);
        };
        if let Some(header) = self.headers.get(reference) {
            return Ok(Shared::clone(header));
        }
        self.expanding.push(reference.clone());
        if self.expanding.iter().filter(|expanding| *expanding == reference).count() > 1 {
            return Err(Error::CircularReference(self.expanding.join(" -> ")));
        }
        let header = self.build_header(raw, location)?;
        self.expanding.pop();
        self.headers.insert(reference.clone(), Shared::clone(&header));
        Ok(header)
    }

    fn build_header(&mut self, raw: &'a Value, location: &str) -> Result<Shared<Header>> {
        let data = self.resolve(raw, location)?;
        Ok(Shared::new(Header {
            schema: self.schemas.field(data, "schema", location)?,
            description: text(data, "description")?,
            required: flag(data, "required"),
            deprecated: flag(data, "deprecated"),
            content: self.content(data, location)?,
            style: optional_string(data, "style")?,
            explode: optional_flag(data, "explode"),
            extensions: extensions(data),
        }))
    }

    fn security_scheme(&self, data: &Object, location: &str) -> Result<SecurityScheme> {
        let name = required_string(data, "type", location)?;
        let kind = match name.as_str() {
            "apiKey" => SecuritySchemeType::ApiKey,
            "oauth2" => SecuritySchemeType::OAuth2,
            "http" => SecuritySchemeType::Http,
            "openIdConnect" => SecuritySchemeType::OpenIdConnect,
            "mutualTLS" if self.version == Version::V3_1 => SecuritySchemeType::MutualTls,
            _ => return invalid(format!("Unsupported security scheme type '{name}' at {location}")),
        };
        let mut scheme = SecurityScheme {
            kind,
            description: String::new(),
            name: None,
            location: None,
            scheme: None,
            bearer_format: None,
            flows: Named::new(),
            open_id_connect_url: None,
            extensions: extensions(data),
        };
        match kind {
            SecuritySchemeType::ApiKey => {
                let sent_in = required_string(data, "in", location)?;
                scheme.location = ParameterLocation::from_document(&sent_in);
                if scheme.location.is_none() {
                    return invalid(format!("Unsupported API key location '{sent_in}' at {location}/in"));
                }
                scheme.name = Some(required_string(data, "name", location)?);
            }
            SecuritySchemeType::OAuth2 => scheme.flows = flows(data, location)?,
            SecuritySchemeType::Http => {
                scheme.scheme = Some(required_string(data, "scheme", location)?.to_ascii_lowercase());
                scheme.bearer_format = optional_string(data, "bearerFormat")?;
            }
            SecuritySchemeType::OpenIdConnect => {
                scheme.open_id_connect_url = Some(required_string(data, "openIdConnectUrl", location)?);
            }
            SecuritySchemeType::MutualTls => {}
        }
        scheme.description = text(data, "description")?;
        Ok(scheme)
    }

    /// An object, or the one its `$ref` leads to.
    fn resolve(&self, raw: &'a Value, location: &str) -> Result<&'a Object> {
        let data = object(Some(raw), location)?;
        if present(data, "$ref").is_none() {
            return Ok(data);
        }
        let reference = required_string(data, "$ref", location)?;
        object(Some(reference::resolve(self.document, &reference)?), &reference)
    }
}

fn info(document: &Object) -> Result<Info> {
    let data = object(document.get("info"), "#/info")?;
    let contact = match present(data, "contact") {
        None => None,
        Some(raw) => {
            let value = object(Some(raw), "#/info/contact")?;
            Some(Contact {
                name: text(value, "name")?,
                url: optional_string(value, "url")?,
                email: optional_string(value, "email")?,
                extensions: extensions(value),
            })
        }
    };
    let license = match present(data, "license") {
        None => None,
        Some(raw) => {
            let value = object(Some(raw), "#/info/license")?;
            Some(License {
                name: required_string(value, "name", "#/info/license")?,
                url: optional_string(value, "url")?,
                identifier: optional_string(value, "identifier")?,
                extensions: extensions(value),
            })
        }
    };
    Ok(Info {
        title: required_string(data, "title", "#/info")?,
        description: text(data, "description")?,
        version: required_string(data, "version", "#/info")?,
        terms_of_service: optional_string(data, "termsOfService")?,
        contact,
        license,
        extensions: extensions(data),
    })
}

fn tags(document: &Object) -> Result<Named<Tag>> {
    let mut tags = Named::new();
    for (index, raw) in optional_list(document, "tags", "#/tags")?.iter().enumerate() {
        let location = format!("#/tags/{index}");
        let data = object(Some(raw), &location)?;
        let name = required_string(data, "name", &location)?;
        let tag = Tag {
            name: name.clone(),
            description: text(data, "description")?,
            external_documentation: external_documentation(data, &location)?,
            extensions: extensions(data),
        };
        tags.insert(name, tag);
    }
    Ok(tags)
}

fn external_documentation(data: &Object, location: &str) -> Result<Option<ExternalDocumentation>> {
    let Some(raw) = present(data, "externalDocs") else { return Ok(None) };
    let location = format!("{location}/externalDocs");
    let data = object(Some(raw), &location)?;
    Ok(Some(ExternalDocumentation {
        url: required_string(data, "url", &location)?,
        description: text(data, "description")?,
        extensions: extensions(data),
    }))
}

/// The servers an object lists, or the ones it inherits.
fn own_servers(data: &Object, location: &str, inherited: &[Shared<Server>]) -> Result<Vec<Shared<Server>>> {
    let Some(raw) = data.get("servers") else { return Ok(inherited.to_vec()) };
    let location = format!("{location}/servers");
    servers(list(raw, &location)?, &location)
}

fn servers(raw: &[Value], location: &str) -> Result<Vec<Shared<Server>>> {
    let read = |(index, raw): (usize, &Value)| {
        let location = format!("{location}/{index}");
        let data = object(Some(raw), &location)?;
        let location_of = format!("{location}/variables");
        let mut variables = Named::new();
        for (name, raw) in optional_object(data, "variables", &location_of)? {
            let location = format!("{location_of}/{name}");
            let value = object(Some(raw), &location)?;
            let variable = ServerVariable {
                values: strings(optional_list(value, "enum", &format!("{location}/enum"))?),
                default: string(&any(value, "default")),
                description: text(value, "description")?,
                extensions: extensions(value),
            };
            variables.insert(name.clone(), variable);
        }
        Ok(Shared::new(Server {
            url: required_string(data, "url", &location)?,
            description: text(data, "description")?,
            variables,
            extensions: extensions(data),
        }))
    };
    raw.iter().enumerate().map(read).collect()
}

fn security(raw: &[Value], location: &str) -> Result<Vec<Shared<SecurityRequirement>>> {
    let read = |(index, raw): (usize, &Value)| {
        let location = format!("{location}/{index}");
        let schemes = object(Some(raw), &location)?
            .iter()
            .map(|(name, scopes)| Ok((name.clone(), strings(list(scopes, &format!("{location}/{name}"))?))))
            .collect::<Result<_>>()?;
        Ok(Shared::new(SecurityRequirement { schemes }))
    };
    raw.iter().enumerate().map(read).collect()
}

fn flows(data: &Object, location: &str) -> Result<Named<OAuthFlow>> {
    let location = format!("{location}/flows");
    let mut flows = Named::new();
    for (name, raw) in optional_object(data, "flows", &location)? {
        let location = format!("{location}/{name}");
        let data = object(Some(raw), &location)?;
        let scopes = optional_object(data, "scopes", &format!("{location}/scopes"))?
            .iter()
            .map(|(scope, raw)| match raw {
                Value::String(description) => Ok((scope.clone(), description.clone())),
                _ => invalid(format!("Expected string at {location}/scopes/{scope}")),
            })
            .collect::<Result<_>>()?;
        let flow = OAuthFlow {
            authorization_url: optional_string(data, "authorizationUrl")?,
            token_url: optional_string(data, "tokenUrl")?,
            refresh_url: optional_string(data, "refreshUrl")?,
            scopes,
        };
        flows.insert(name.clone(), flow);
    }
    Ok(flows)
}
