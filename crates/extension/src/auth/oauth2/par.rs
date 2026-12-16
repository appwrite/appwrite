//! PHP's pushed authorization request value, including its private promoted properties.

use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::flags::MethodFlags;
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_auth::oauth2::Par;

use crate::classes::engine::{self, Declared, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

const CLASS_NAME: &str = "Utopia\\Auth\\OAuth2\\PAR";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static PREFIX: Property = Property::new("prefix");
static ID: Property = Property::new("id");

const PARTS: &[leaf::Param] = &[("prefix", MAY_BE_STRING, None), ("id", MAY_BE_STRING, None)];
const METHODS: &[Method] = &[
    Method { name: "__construct", handler: guarded!(construct), flags: leaf::PRIVATE, params: PARTS, returns: 0 },
    Method {
        name: "fromId",
        handler: guarded!(from_id),
        flags: PUBLIC.union(MethodFlags::Static),
        params: PARTS,
        returns: leaf::CLASS,
    },
    Method {
        name: "fromRequestUri",
        handler: guarded!(from_request_uri),
        flags: PUBLIC.union(MethodFlags::Static),
        params: &[("prefix", MAY_BE_STRING, None), ("requestUri", MAY_BE_STRING, None)],
        returns: leaf::CLASS,
    },
    Method { name: "id", handler: guarded!(id), flags: PUBLIC, params: &[], returns: MAY_BE_STRING },
    Method { name: "requestUri", handler: guarded!(request_uri), flags: PUBLIC, params: &[], returns: MAY_BE_STRING },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(CLASS_NAME, METHODS)
        .registration(|class, tables| {
            for property in [&PREFIX, &ID] {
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
            for method in ["fromid", "fromrequesturi"] {
                if let Some(info) = engine::arg_info(class, method) {
                    engine::set_class_type(&mut info[0], CLASS_NAME);
                }
            }
        })
        .register()
}

fn arguments(ex: &mut ExecuteData, function: &str) -> Option<(Zval, Zval)> {
    let count = engine::args_count(ex);
    if count < 2 {
        engine::too_few(ex, function, count, 2, 2);
        return None;
    }
    let first = engine::arg(ex, 0)?;
    let prefix = engine::str_zval_arg(ex, 1, first)?;
    let second = engine::arg(ex, 1)?;
    Some((prefix, engine::str_zval_arg(ex, 2, second)?))
}

fn initialize(object: &mut ZendObject, prefix: Zval, id: Zval) {
    let class = leaf::stored(&CLASS);
    engine::initialize(class, object, &PREFIX, prefix);
    if !engine::has_exception() {
        engine::initialize(class, object, &ID, id);
    }
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some((prefix, id)) = arguments(ex, "Utopia\\Auth\\OAuth2\\PAR::__construct") else { return };
    if let Some(this) = leaf::this(ex) {
        initialize(this, prefix, id);
    }
}

fn from_id(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some((prefix, id)) = arguments(ex, "Utopia\\Auth\\OAuth2\\PAR::fromId") else { return };
    let (Some(p), Some(i)) = (prefix.zend_str(), id.zend_str()) else { return };
    if let Err(error) = Par::from_id(p.as_bytes(), i.as_bytes()) {
        return super::exception(error).throw();
    }
    create(retval, prefix, id);
}

fn from_request_uri(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some((prefix, uri)) = arguments(ex, "Utopia\\Auth\\OAuth2\\PAR::fromRequestUri") else { return };
    let (Some(p), Some(u)) = (prefix.zend_str(), uri.zend_str()) else { return };
    let parsed = match Par::from_request_uri(p.as_bytes(), u.as_bytes()) {
        Ok(value) => value,
        Err(error) => return super::exception(error).throw(),
    };
    create(retval, prefix, engine::string(parsed.id()));
}

fn create(retval: &mut Zval, prefix: Zval, id: Zval) {
    let mut object = ZendObject::new(leaf::stored(&CLASS));
    initialize(&mut object, prefix, id);
    retval.set_object(&mut object);
}

fn id(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(this) = leaf::this(ex) else { return };
    if let Some(value) = engine::get(leaf::stored(&CLASS), this, &ID) {
        *retval = value;
    }
}

fn request_uri(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(this) = leaf::this(ex) else { return };
    let class = leaf::stored(&CLASS);
    let Some(prefix) = engine::get(class, this, &PREFIX) else { return };
    let Some(id) = engine::get(class, this, &ID) else { return };
    let (Some(p), Some(i)) = (prefix.zend_str(), id.zend_str()) else { return };
    leaf::set_built(retval, |buffer, _| {
        buffer.extend_from_slice(p.as_bytes());
        buffer.extend_from_slice(i.as_bytes());
        Some(())
    });
}
