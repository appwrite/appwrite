//! PHP's registered redirect URIs, with opt-in loopback port matching.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::MethodFlags;
use ext_php_rs::types::{ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_auth::oauth2::RedirectUris;

use crate::classes::engine::{
    self, Declared, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_NULL, MAY_BE_STRING, Property, PropertyType,
};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

const NAME: &str = "Utopia\\Auth\\OAuth2\\RedirectUris";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static URIS: Property = Property::new("uris");

const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PRIVATE,
        params: &[("uris", MAY_BE_ARRAY, None)],
        returns: 0,
    },
    Method {
        name: "from",
        handler: guarded!(from),
        flags: PUBLIC.union(MethodFlags::Static),
        params: &[("uris", MAY_BE_ARRAY, None)],
        returns: leaf::CLASS,
    },
    Method {
        name: "matches",
        handler: guarded!(matches),
        flags: PUBLIC,
        params: &[("presented", MAY_BE_STRING, None), ("allowLoopback", MAY_BE_BOOL, Some("false"))],
        returns: MAY_BE_BOOL,
    },
    Method { name: "toArray", handler: guarded!(to_array), flags: PUBLIC, params: &[], returns: MAY_BE_ARRAY },
    Method {
        name: "loopbackParts",
        handler: guarded!(parts),
        flags: leaf::PRIVATE,
        params: &[("uri", MAY_BE_STRING, None)],
        returns: MAY_BE_ARRAY | MAY_BE_NULL,
    },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .registration(|class, tables| {
            engine::declare_private_constant(
                class,
                "LOOPBACK_HOSTS",
                engine::string_list(&["localhost", "127.0.0.1", "[::1]"]),
                MAY_BE_ARRAY,
            );
            engine::declare_property(
                class,
                &URIS,
                PropertyType::Mask(MAY_BE_ARRAY),
                Declared { private: true, readonly: true, promoted: true },
                None,
            );
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &[]);
            if let Some(info) = engine::arg_info(class, "from") {
                engine::set_class_type(&mut info[0], NAME);
            }
        })
        .register()
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\RedirectUris::__construct") else { return };
    let Some(uris) = engine::array_arg(ex, 1, arg) else { return };
    if let Some(this) = leaf::this(ex) {
        engine::initialize(leaf::stored(&CLASS), this, &URIS, uris);
    }
}

fn from(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\RedirectUris::from") else { return };
    let Some(input) = engine::array_arg(ex, 1, arg) else { return };
    let Some(items) = input.array() else { return };
    let mut filtered = ZendHashTable::new();
    for item in engine::values(items) {
        let value = item.dereference();
        if value.zend_str().is_some_and(|s| !s.as_bytes().is_empty())
            && let Err(error) = filtered.push(value.shallow_clone())
        {
            return PhpException::from(error).throw();
        }
    }
    let mut uris = Zval::new();
    uris.set_hashtable(filtered);
    *retval = new_object(uris);
}

pub(super) fn new_object(uris: Zval) -> Zval {
    let mut retval = Zval::new();
    let class = leaf::stored(&CLASS);
    let mut object = ZendObject::new(class);
    engine::initialize(class, &mut object, &URIS, uris);
    retval.set_object(&mut object);
    retval
}

fn registered(ex: &mut ExecuteData) -> Option<Zval> {
    engine::get(leaf::stored(&CLASS), leaf::this(ex)?, &URIS)
}

fn to_array(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(uris) = registered(ex) {
        *retval = uris;
    }
}

fn matches(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = engine::arg(ex, 0) else {
        return engine::too_few(ex, "Utopia\\Auth\\OAuth2\\RedirectUris::matches", 0, 1, 2);
    };
    let Some(presented) = engine::str_zval_arg(ex, 1, arg) else { return };
    let allow = match engine::arg(ex, 1) {
        Some(flag) => {
            let Some(flag) = engine::bool_arg(ex, 2, flag) else { return };
            flag
        }
        None => false,
    };
    let Some(text) = presented.zend_str() else { return };
    let Some(uris) = registered(ex) else { return };
    let Some(items) = uris.array() else { return };
    let strings = || engine::values(items).filter_map(|value| value.dereference().zend_str().map(|s| s.as_bytes()));
    retval.set_bool(RedirectUris::matches_strings(strings, text.as_bytes(), allow));
}

fn parts(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\RedirectUris::loopbackParts") else { return };
    let Some(uri) = engine::str_zval_arg(ex, 1, arg) else { return };
    let Some(text) = uri.zend_str() else { return };
    let Some(parts) = RedirectUris::loopback_parts(text.as_bytes()) else { return retval.set_null() };
    let mut result = ZendHashTable::new();
    for (name, value) in ["host", "path", "query"].into_iter().zip(parts) {
        if let Err(error) = result.insert(name, engine::string(&value)) {
            return PhpException::from(error).throw();
        }
    }
    retval.set_hashtable(result);
}
