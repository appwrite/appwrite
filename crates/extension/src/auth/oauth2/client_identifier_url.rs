//! PHP's client identifier URL keeps the original value alongside the parsed host.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::flags::MethodFlags;
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_auth::oauth2::ClientIdentifierUrl;

use crate::classes::engine::{self, Declared, MAY_BE_BOOL, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

const CLASS_NAME: &str = "Utopia\\Auth\\OAuth2\\ClientIdentifierUrl";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static VALUE: Property = Property::new("value");
static HOST: Property = Property::new("host");

const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PRIVATE,
        params: &[("value", MAY_BE_STRING, None), ("host", MAY_BE_STRING, None)],
        returns: 0,
    },
    Method {
        name: "isCandidate",
        handler: guarded!(candidate),
        flags: PUBLIC.union(MethodFlags::Static),
        params: &[("value", MAY_BE_STRING, None)],
        returns: MAY_BE_BOOL,
    },
    Method {
        name: "fromString",
        handler: guarded!(from_string),
        flags: PUBLIC.union(MethodFlags::Static),
        params: &[("value", MAY_BE_STRING, None), ("allowHttp", MAY_BE_BOOL, Some("false"))],
        returns: leaf::CLASS,
    },
    Method { name: "toString", handler: guarded!(to_string), flags: PUBLIC, params: &[], returns: MAY_BE_STRING },
    Method { name: "host", handler: guarded!(host), flags: PUBLIC, params: &[], returns: MAY_BE_STRING },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(CLASS_NAME, METHODS)
        .registration(|class, tables| {
            for property in [&VALUE, &HOST] {
                engine::declare_property(
                    class,
                    property,
                    PropertyType::Mask(MAY_BE_STRING),
                    Declared { private: true, readonly: true, promoted: true },
                    None,
                );
            }
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &[]);
            if let Some(info) = engine::arg_info(class, "fromstring") {
                engine::set_class_type(&mut info[0], CLASS_NAME);
            }
        })
        .register()
}

fn initialize(object: &mut ZendObject, value: Zval, host: Zval) {
    let class = leaf::stored(&CLASS);
    engine::initialize(class, object, &VALUE, value);
    if !engine::has_exception() {
        engine::initialize(class, object, &HOST, host);
    }
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some((value, host)) = super::string_pair(ex, "Utopia\\Auth\\OAuth2\\ClientIdentifierUrl::__construct") else {
        return;
    };
    if let Some(this) = leaf::this(ex) {
        initialize(this, value, host);
    }
}

fn candidate(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\ClientIdentifierUrl::isCandidate") else { return };
    let Some(value) = engine::str_zval_arg(ex, 1, arg) else { return };
    if let Some(text) = value.zend_str() {
        retval.set_bool(ClientIdentifierUrl::is_candidate(text.as_bytes()));
    }
}

fn from_string(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = engine::arg(ex, 0) else {
        return engine::too_few(ex, "Utopia\\Auth\\OAuth2\\ClientIdentifierUrl::fromString", 0, 1, 2);
    };
    let Some(value) = engine::str_zval_arg(ex, 1, arg) else { return };
    let allow_http = match engine::arg(ex, 1) {
        Some(flag) => {
            let Some(flag) = engine::bool_arg(ex, 2, flag) else { return };
            flag
        }
        None => false,
    };
    let Some(text) = value.zend_str() else { return };
    let identifier = match ClientIdentifierUrl::from_string(text.as_bytes(), allow_http) {
        Ok(identifier) => identifier,
        Err(error) => return super::exception(error).throw(),
    };
    let mut object = ZendObject::new(leaf::stored(&CLASS));
    initialize(&mut object, value, engine::string(identifier.host()));
    retval.set_object(&mut object);
}

fn to_string(ex: &mut ExecuteData, retval: &mut Zval) {
    read(ex, retval, &VALUE);
}

fn host(ex: &mut ExecuteData, retval: &mut Zval) {
    read(ex, retval, &HOST);
}

fn read(ex: &mut ExecuteData, retval: &mut Zval, property: &Property) {
    let Some(this) = leaf::this(ex) else { return };
    if let Some(value) = engine::get(leaf::stored(&CLASS), this, property) {
        *retval = value;
    }
}
