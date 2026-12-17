//! PHP client metadata preserves extension fields and the original identifier object.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::flags::{ConstantFlags, MethodFlags};
use ext_php_rs::types::{ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use php_std::{Array, ArrayKey, Str, Value};
use utopia_auth::oauth2::ClientIdMetadataDocument as Document;

use crate::classes::engine::{
    self, Callee, Declared, Key, KeyRef, MAY_BE_ANY, MAY_BE_ARRAY, MAY_BE_STRING, Property, PropertyType,
};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

const NAME: &str = "Utopia\\Auth\\OAuth2\\ClientIdMetadataDocument";
const CLIENT: &str = "Utopia\\Auth\\OAuth2\\ClientIdentifierUrl";
const REDIRECTS: &str = "Utopia\\Auth\\OAuth2\\RedirectUris";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static TO_STRING: Callee = Callee::new("toString");
static CLIENT_ID: Property = Property::new("clientId");
static METADATA: Property = Property::new("metadata");
static AUTH_METHOD: Property = Property::new("tokenEndpointAuthMethod");
static GRANTS: Property = Property::new("grantTypes");
static RESPONSES: Property = Property::new("responseTypes");
static URIS: Property = Property::new("redirectUris");
const FIELDS: [&Property; 6] = [&CLIENT_ID, &METADATA, &AUTH_METHOD, &GRANTS, &RESPONSES, &URIS];
const ID: leaf::Param = ("clientId", leaf::CLASS, None);
const INPUT: leaf::Param = ("metadata", MAY_BE_ARRAY, None);
const FACTORY: MethodFlags = PUBLIC.union(MethodFlags::Static);
const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PRIVATE,
        params: &[
            ID,
            INPUT,
            ("tokenEndpointAuthMethod", MAY_BE_STRING, None),
            ("grantTypes", MAY_BE_ARRAY, None),
            ("responseTypes", MAY_BE_ARRAY, None),
            ("redirectUris", leaf::CLASS, None),
        ],
        returns: 0,
    },
    Method {
        name: "fromJson",
        handler: guarded!(from_json),
        flags: FACTORY,
        params: &[ID, ("json", MAY_BE_STRING, None)],
        returns: leaf::CLASS,
    },
    Method {
        name: "fromArray",
        handler: guarded!(from_array),
        flags: FACTORY,
        params: &[ID, INPUT],
        returns: leaf::CLASS,
    },
    Method { name: "clientId", handler: guarded!(client_id), flags: PUBLIC, params: &[], returns: leaf::CLASS },
    Method {
        name: "tokenEndpointAuthMethod",
        handler: guarded!(auth_method),
        flags: PUBLIC,
        params: &[],
        returns: MAY_BE_STRING,
    },
    Method { name: "grantTypes", handler: guarded!(grant_types), flags: PUBLIC, params: &[], returns: MAY_BE_ARRAY },
    Method {
        name: "responseTypes",
        handler: guarded!(response_types),
        flags: PUBLIC,
        params: &[],
        returns: MAY_BE_ARRAY,
    },
    Method { name: "redirectUris", handler: guarded!(redirect_uris), flags: PUBLIC, params: &[], returns: leaf::CLASS },
    Method {
        name: "get",
        handler: guarded!(get),
        flags: PUBLIC,
        params: &[("property", MAY_BE_STRING, None), ("default", MAY_BE_ANY, Some("null"))],
        returns: MAY_BE_ANY,
    },
    Method { name: "toArray", handler: guarded!(to_array), flags: PUBLIC, params: &[], returns: MAY_BE_ARRAY },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .registration(|class, tables| {
            TO_STRING.intern();
            for (name, items) in [
                ("STRING_METADATA_PROPERTIES", Document::STRING_METADATA_PROPERTIES),
                ("PRIVATE_JWK_PARAMETERS", Document::PRIVATE_JWK_PARAMETERS),
            ] {
                engine::declare_constant_as(
                    class,
                    name,
                    engine::string_list(items),
                    MAY_BE_ARRAY,
                    ConstantFlags::Private,
                );
            }
            for property in FIELDS {
                let ty = match property.name() {
                    "clientId" => PropertyType::Class { name: CLIENT, nullable: false },
                    "redirectUris" => PropertyType::Class { name: REDIRECTS, nullable: false },
                    "tokenEndpointAuthMethod" => PropertyType::Mask(MAY_BE_STRING),
                    _ => PropertyType::Mask(MAY_BE_ARRAY),
                };
                engine::declare_property(
                    class,
                    property,
                    ty,
                    Declared { private: true, readonly: true, promoted: true },
                    None,
                );
            }
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &[]);
            for (method, index, ty) in [
                ("__construct", 1, CLIENT),
                ("__construct", 6, REDIRECTS),
                ("fromjson", 1, CLIENT),
                ("fromarray", 1, CLIENT),
                ("fromjson", 0, NAME),
                ("fromarray", 0, NAME),
                ("clientid", 0, CLIENT),
                ("redirecturis", 0, REDIRECTS),
            ] {
                if let Some(info) = engine::arg_info(class, method) {
                    engine::set_class_type(&mut info[index], ty);
                }
            }
        })
        .register()
}

fn initialize(this: &mut ZendObject, values: [Zval; 6]) {
    for (property, value) in FIELDS.into_iter().zip(values) {
        engine::initialize(leaf::stored(&CLASS), this, property, value);
        if engine::has_exception() {
            break;
        }
    }
}

fn object_arg(ex: &mut ExecuteData, index: usize, name: &str) -> Option<Zval> {
    let value = engine::arg(ex, index)?.dereference();
    if !value.object().is_some_and(|o| o.instance_of(ClassEntry::try_find(name).expect("registered dependency"))) {
        engine::type_error(ex, index as u32 + 1, name, value);
        return None;
    }
    Some(value.shallow_clone())
}

fn array_arg(ex: &mut ExecuteData, index: usize) -> Option<Zval> {
    let arg = engine::arg(ex, index)?;
    engine::array_arg(ex, index as u32 + 1, arg)
}

fn string_arg(ex: &mut ExecuteData, index: usize) -> Option<Zval> {
    let arg = engine::arg(ex, index)?;
    engine::str_zval_arg(ex, index as u32 + 1, arg)
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let n = engine::args_count(ex);
    if n < 6 {
        return engine::too_few(ex, "Utopia\\Auth\\OAuth2\\ClientIdMetadataDocument::__construct", n, 6, 6);
    }
    let Some(id) = object_arg(ex, 0, CLIENT) else { return };
    let Some(metadata) = array_arg(ex, 1) else { return };
    let Some(method) = string_arg(ex, 2) else { return };
    let Some(grants) = array_arg(ex, 3) else { return };
    let Some(responses) = array_arg(ex, 4) else { return };
    let Some(uris) = object_arg(ex, 5, REDIRECTS) else { return };
    if let Some(this) = leaf::this(ex) {
        initialize(this, [id, metadata, method, grants, responses, uris]);
    }
}

fn from_json(ex: &mut ExecuteData, retval: &mut Zval) {
    factory(ex, retval, true);
}
fn from_array(ex: &mut ExecuteData, retval: &mut Zval) {
    factory(ex, retval, false);
}

fn factory(ex: &mut ExecuteData, retval: &mut Zval, json: bool) {
    let n = engine::args_count(ex);
    if n < 2 {
        let method = if json { "fromJson" } else { "fromArray" };
        return engine::too_few(ex, &format!("{NAME}::{method}"), n, 2, 2);
    }
    let Some(id) = object_arg(ex, 0, CLIENT) else { return };
    let (metadata, original) = if json {
        let Some(input) = string_arg(ex, 1) else { return };
        let Some(text) = input.zend_str() else { return };
        match Document::decode(text.as_bytes()) {
            Ok(array) => (array, None),
            Err(error) => return super::exception(error).throw(),
        }
    } else {
        let Some(input) = array_arg(ex, 1) else { return };
        let Some(items) = input.array() else { return };
        (validation_fields(items), Some(input))
    };
    let Some(url) = engine::call_method(&id, &TO_STRING, &[]) else { return };
    let Some(url) = url.zend_str() else { return };
    let registration = match Document::validate(url.as_bytes(), &metadata) {
        Ok(fields) => fields,
        Err(error) => return super::exception(error).throw(),
    };
    let mut object = ZendObject::new(leaf::stored(&CLASS));
    initialize(
        &mut object,
        [
            id,
            original.unwrap_or_else(|| json_array(&metadata)),
            engine::string(&registration.token_endpoint_auth_method),
            strings(&registration.grant_types),
            strings(&registration.response_types),
            super::redirect_uris::new_object(strings(registration.redirect_uris.to_vec())),
        ],
    );
    retval.set_object(&mut object);
}

// Validation only reads strings, list structure and JWK member names. Never
// recurse into arbitrary extension values, which can include cyclic references.
fn validation_fields(items: &ZendHashTable) -> Array {
    engine::keyed_values(items)
        .filter_map(|(key, value)| {
            let KeyRef::Name(key) = key else { return None };
            let name = key.as_bytes();
            let value = match name {
                b"grant_types" | b"response_types" | b"contacts" | b"redirect_uris" | b"post_logout_redirect_uris" => {
                    map_array(value, validation_string)
                }
                b"jwks" => engine::array_get(value, &Key::of(b"keys"))
                    .map(|keys| {
                        let keys = map_array(keys, |jwk| map_array(jwk, |_| Value::Null));
                        Value::Array([(ArrayKey::from_bytes(b"keys"), keys)].into_iter().collect())
                    })
                    .unwrap_or_default(),
                b"client_id" | b"token_endpoint_auth_method" => validation_string(value),
                b"client_secret" | b"client_secret_expires_at" => Value::Null,
                _ if Document::STRING_METADATA_PROPERTIES.iter().any(|field| field.as_bytes() == name) => {
                    validation_string(value)
                }
                _ => return None,
            };
            Some((ArrayKey::from_bytes(name), value))
        })
        .collect()
}

fn validation_string(value: &Zval) -> Value {
    value.dereference().zend_str().map(|s| Value::Str(Str::copy_from(s.as_bytes()))).unwrap_or_default()
}

fn map_array(value: &Zval, map: impl Fn(&Zval) -> Value) -> Value {
    let Some(items) = value.dereference().array() else { return Value::Null };
    Value::Array(
        engine::keyed_values(items)
            .map(|(key, v)| {
                let key = match key {
                    KeyRef::Index(i) => ArrayKey::Int(i),
                    KeyRef::Name(name) => ArrayKey::from_bytes(name.as_bytes()),
                };
                (key, map(v))
            })
            .collect(),
    )
}

fn json_array(items: &Array) -> Zval {
    let mut table = ZendHashTable::new();
    for (key, value) in items.iter() {
        let key = match key {
            php_std::types::KeyRef::Int(i) => Key::Index(i),
            php_std::types::KeyRef::Str(name) => Key::Name(name.to_vec()),
        };
        let mut item = Zval::new();
        match value {
            Value::Null => {}
            Value::Bool(v) => item.set_bool(*v),
            Value::Int(v) => item.set_long(*v),
            Value::Float(v) => item.set_double(*v),
            Value::Str(v) => item = engine::string(v.as_bytes()),
            Value::Array(v) | Value::Object(v) => item = json_array(v),
            Value::Ext(never) => match *never {},
        }
        engine::update(&mut table, &key, item);
    }
    let mut result = Zval::new();
    result.set_hashtable(table);
    result
}

fn strings(values: &[Vec<u8>]) -> Zval {
    let mut table = ZendHashTable::new();
    for (i, value) in values.iter().enumerate() {
        engine::update(&mut table, &Key::Index(i as i64), engine::string(value));
    }
    let mut result = Zval::new();
    result.set_hashtable(table);
    result
}

fn read(ex: &mut ExecuteData, property: &Property) -> Option<Zval> {
    engine::get(leaf::stored(&CLASS), leaf::this(ex)?, property)
}
fn get(ex: &mut ExecuteData, retval: &mut Zval) {
    if engine::args_count(ex) == 0 {
        return engine::too_few(ex, "Utopia\\Auth\\OAuth2\\ClientIdMetadataDocument::get", 0, 1, 2);
    }
    let Some(property) = string_arg(ex, 0) else { return };
    let Some(name) = property.zend_str() else { return };
    let Some(metadata) = read(ex, &METADATA) else { return };
    if let Some(value) = engine::array_get(&metadata, &Key::of(name.as_bytes())) {
        *retval = value.dereference().shallow_clone();
    } else if let Some(default) = engine::arg(ex, 1) {
        *retval = default.dereference().shallow_clone();
    }
}
fn client_id(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(value) = read(ex, &CLIENT_ID) {
        *retval = value;
    }
}
fn auth_method(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(value) = read(ex, &AUTH_METHOD) {
        *retval = value;
    }
}
fn grant_types(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(value) = read(ex, &GRANTS) {
        *retval = value;
    }
}
fn response_types(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(value) = read(ex, &RESPONSES) {
        *retval = value;
    }
}
fn redirect_uris(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(value) = read(ex, &URIS) {
        *retval = value;
    }
}
fn to_array(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(value) = read(ex, &METADATA) {
        *retval = value;
    }
}
