//! Client ID Metadata Documents: the metadata an OAuth2 client publishes at
//! its client identifier URL.

use php_std::json::{self, Flags};
use php_std::types::KeyRef;
use php_std::{Array, ArrayKey, Str, Value};

use super::{ClientIdentifierUrl, RedirectUris, parse_url};
use crate::Error;

/// Standard metadata whose values must be strings.
const STRING_PROPERTIES: [&str; 9] = [
    "client_name",
    "client_uri",
    "logo_uri",
    "policy_uri",
    "tos_uri",
    "jwks_uri",
    "scope",
    "software_id",
    "software_version",
];

/// JWK members carrying private or symmetric key material.
const PRIVATE_JWK_PARAMETERS: [&str; 8] = ["d", "dp", "dq", "k", "oth", "p", "q", "qi"];

/// A validated OAuth Client ID Metadata Document. Unknown metadata is kept.
///
/// PHP: `Utopia\Auth\OAuth2\ClientIdMetadataDocument`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientIdMetadataDocument {
    client_id: ClientIdentifierUrl,
    metadata: Array,
    registration: ClientRegistration,
}

/// Validated registration fields for callers that retain their own metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientRegistration {
    pub token_endpoint_auth_method: Vec<u8>,
    pub grant_types: Vec<Vec<u8>>,
    pub response_types: Vec<Vec<u8>>,
    pub redirect_uris: RedirectUris,
}

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidClientMetadata(message.into())
}

fn key(name: &str) -> ArrayKey {
    ArrayKey::from_bytes(name.as_bytes())
}

/// `normalizeJsonValue()`: `stdClass` objects become arrays, recursively.
fn normalize(value: Value) -> Value {
    match value {
        Value::Object(o) => Value::Array(
            o.iter()
                .map(|(k, v)| {
                    let key = match k {
                        KeyRef::Int(i) => ArrayKey::Int(i),
                        KeyRef::Str(s) => ArrayKey::from_bytes(s),
                    };
                    (key, normalize(v.clone()))
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(|(k, v)| (k.to_owned(), normalize(v.clone()))).collect()),
        other => other,
    }
}

/// `stringList()`: a list of non-empty strings, or `default` when absent.
fn string_list(metadata: &Array, property: &str, default: &[&str]) -> Result<Vec<Vec<u8>>, Error> {
    let Some(values) = metadata.get(&key(property)) else {
        return Ok(default.iter().map(|s| s.as_bytes().to_vec()).collect());
    };
    let Value::Array(values) = values else {
        return Err(invalid(format!("{property} must be a list of strings.")));
    };
    if !values.is_list() {
        return Err(invalid(format!("{property} must be a list of strings.")));
    }
    values
        .iter()
        .map(|(_, v)| match v {
            Value::Str(s) if !s.is_empty() => Ok(s.to_vec()),
            _ => Err(invalid(format!("{property} must contain non-empty strings."))),
        })
        .collect()
}

/// `validateRedirectUri()`.
fn validate_redirect_uri(uri: &[u8]) -> Result<(), Error> {
    let ok =
        parse_url(uri).is_some_and(|p| p.scheme.is_some_and(|s| !s.is_empty() && s != b"0") && p.fragment.is_none());
    if !ok {
        return Err(invalid("redirect URIs must be absolute URIs without fragments."));
    }
    Ok(())
}

/// `validateJwks()`.
fn validate_jwks(jwks: &Value) -> Result<(), Error> {
    let keys = match jwks {
        Value::Array(set) => match set.get(&key("keys")) {
            Some(Value::Array(keys)) if keys.is_list() => keys,
            _ => return Err(invalid("jwks must be a JSON Web Key Set object.")),
        },
        _ => return Err(invalid("jwks must be a JSON Web Key Set object.")),
    };
    for (_, jwk) in keys.iter() {
        let Value::Array(jwk) = jwk else {
            return Err(invalid("jwks must contain JSON Web Key objects."));
        };
        if jwk.is_list() {
            return Err(invalid("jwks must contain JSON Web Key objects."));
        }
        if PRIVATE_JWK_PARAMETERS.iter().any(|p| jwk.get(&key(p)).is_some()) {
            return Err(invalid("jwks must not contain private or symmetric key material."));
        }
    }
    Ok(())
}

impl ClientIdMetadataDocument {
    /// Parses and validates the JSON document fetched from `client_id`.
    ///
    /// Fails with [`Error::InvalidClientMetadata`] when it is not a JSON
    /// object or fails [`ClientIdMetadataDocument::from_array`]'s checks.
    ///
    /// PHP: `fromJson($clientId, $json)`.
    pub fn from_json(client_id: ClientIdentifierUrl, json: &[u8]) -> Result<Self, Error> {
        Self::from_array(client_id, Self::decode(json)?)
    }

    /// Decode the JSON object before validating its registration fields.
    pub fn decode(json: &[u8]) -> Result<Array, Error> {
        let decoded = json::decode(json, None, json::DEFAULT_DEPTH, Flags::THROW_ON_ERROR)
            .map_err(|_| invalid("Client ID Metadata Document is not valid JSON."))?;
        if !matches!(decoded, Value::Object(_)) {
            return Err(invalid("Client ID Metadata Document must be a JSON object."));
        }
        let Value::Array(metadata) = normalize(decoded) else {
            return Err(invalid("Client ID Metadata Document must be a JSON object."));
        };
        Ok(metadata)
    }

    /// Validates decoded metadata for `client_id`.
    ///
    /// Its `client_id` must equal the URL exactly; it must declare a
    /// `token_endpoint_auth_method` that is not a shared secret and hold no
    /// client secret; lists must hold non-empty strings, redirect URIs be
    /// absolute without fragments, and `jwks` hold only public keys (and not
    /// alongside `jwks_uri`). Fails with [`Error::InvalidClientMetadata`].
    ///
    /// PHP: `fromArray($clientId, $metadata)`.
    pub fn from_array(client_id: ClientIdentifierUrl, metadata: Array) -> Result<Self, Error> {
        let registration = Self::validate(client_id.as_bytes(), &metadata)?;
        Ok(Self { client_id, metadata, registration })
    }

    /// Standard string fields and prohibited JWK members exposed by the PHP class.
    pub const STRING_METADATA_PROPERTIES: &'static [&'static str] = &STRING_PROPERTIES;
    pub const PRIVATE_JWK_PARAMETERS: &'static [&'static str] = &PRIVATE_JWK_PARAMETERS;

    /// Validate against the supplied identifier without reparsing its URL.
    pub fn validate(client_id: &[u8], metadata: &Array) -> Result<ClientRegistration, Error> {
        if metadata.get(&key("client_id")) != Some(&Value::Str(Str::copy_from(client_id))) {
            return Err(invalid("client_id must exactly match the Client Identifier URL."));
        }
        for property in ["client_secret", "client_secret_expires_at"] {
            if metadata.get(&key(property)).is_some() {
                return Err(invalid(format!("Client ID Metadata Documents must not contain {property}.")));
            }
        }
        let method = match metadata.get(&key("token_endpoint_auth_method")) {
            Some(Value::Str(m)) if !m.is_empty() => m.clone(),
            _ => return Err(invalid("token_endpoint_auth_method must be explicitly declared.")),
        };
        if method.starts_with(b"client_secret_") {
            return Err(invalid("token_endpoint_auth_method must not use a shared symmetric secret."));
        }
        let grant_types = string_list(metadata, "grant_types", &["authorization_code"])?;
        let response_types = string_list(metadata, "response_types", &["code"])?;
        let redirect_uris = string_list(metadata, "redirect_uris", &[])?;
        for uri in &redirect_uris {
            validate_redirect_uri(uri)?;
        }
        string_list(metadata, "contacts", &[])?;
        for uri in string_list(metadata, "post_logout_redirect_uris", &[])? {
            validate_redirect_uri(&uri)?;
        }
        for property in STRING_PROPERTIES {
            if let Some(v) = metadata.get(&key(property))
                && !matches!(v, Value::Str(_))
            {
                return Err(invalid(format!("{property} must be a string.")));
            }
        }
        let jwks = metadata.get(&key("jwks"));
        if jwks.is_some() && metadata.get(&key("jwks_uri")).is_some() {
            return Err(invalid("jwks and jwks_uri must not both be present."));
        }
        if let Some(jwks) = jwks {
            validate_jwks(jwks)?;
        }
        let redirect_uris = RedirectUris::from_strings(redirect_uris.iter().map(Vec::as_slice));
        Ok(ClientRegistration {
            token_endpoint_auth_method: method.to_vec(),
            grant_types,
            response_types,
            redirect_uris,
        })
    }

    /// The client identifier URL.
    ///
    /// PHP: `clientId()`.
    pub fn client_id(&self) -> &ClientIdentifierUrl {
        &self.client_id
    }

    /// The declared `token_endpoint_auth_method`, such as `none` or
    /// `private_key_jwt`.
    ///
    /// PHP: `tokenEndpointAuthMethod()`.
    pub fn token_endpoint_auth_method(&self) -> &[u8] {
        &self.registration.token_endpoint_auth_method
    }

    /// The `grant_types`, `authorization_code` when absent.
    ///
    /// PHP: `grantTypes()`.
    pub fn grant_types(&self) -> &[Vec<u8>] {
        &self.registration.grant_types
    }

    /// The `response_types`, `code` when absent.
    ///
    /// PHP: `responseTypes()`.
    pub fn response_types(&self) -> &[Vec<u8>] {
        &self.registration.response_types
    }

    /// The registered `redirect_uris`.
    ///
    /// PHP: `redirectUris()`.
    pub fn redirect_uris(&self) -> &RedirectUris {
        &self.registration.redirect_uris
    }

    /// The value of the metadata `property`, including a null value; `None`
    /// when absent.
    ///
    /// PHP: `get($property)`.
    pub fn get(&self, property: &[u8]) -> Option<&Value> {
        self.metadata.get(&ArrayKey::from_bytes(property))
    }

    /// All the metadata, as decoded.
    ///
    /// PHP: `toArray()`.
    pub fn to_array(&self) -> &Array {
        &self.metadata
    }
}
