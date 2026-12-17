//! OAuth2 resource indicators (RFC 8707).
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::MethodFlags;
use ext_php_rs::types::{ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use php_std::{Array, Str, Value};
use utopia_auth::oauth2::{ResourceIndicators, Resources};

use crate::classes::engine::{
    self, Declared, KeyRef, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_NULL, MAY_BE_STRING, Property, PropertyType,
};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

const NAME: &str = "Utopia\\Auth\\OAuth2\\ResourceIndicators";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static RESOURCES: Property = Property::new("resources");
const INPUT: u32 = MAY_BE_ARRAY | MAY_BE_STRING | MAY_BE_NULL;

const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PRIVATE,
        params: &[("resources", MAY_BE_ARRAY, None)],
        returns: 0,
    },
    Method {
        name: "from",
        handler: guarded!(from),
        flags: PUBLIC.union(MethodFlags::Static),
        params: &[("value", INPUT, None), ("audience", MAY_BE_STRING | MAY_BE_NULL, Some("null"))],
        returns: leaf::CLASS,
    },
    Method {
        name: "isSubsetOf",
        handler: guarded!(subset),
        flags: PUBLIC,
        params: &[("granted", leaf::CLASS, None)],
        returns: MAY_BE_BOOL,
    },
    Method {
        name: "equals",
        handler: guarded!(equals),
        flags: PUBLIC,
        params: &[("resources", leaf::CLASS, None)],
        returns: MAY_BE_BOOL,
    },
    Method {
        name: "audience",
        handler: guarded!(audience),
        flags: PUBLIC,
        params: &[("defaultAudience", MAY_BE_STRING, None)],
        returns: MAY_BE_ARRAY,
    },
    Method { name: "toArray", handler: guarded!(to_array), flags: PUBLIC, params: &[], returns: MAY_BE_ARRAY },
    Method {
        name: "isValid",
        handler: guarded!(valid),
        flags: leaf::PRIVATE,
        params: &[("resource", MAY_BE_STRING, None)],
        returns: MAY_BE_BOOL,
    },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .registration(|class, tables| {
            engine::declare_property(
                class,
                &RESOURCES,
                PropertyType::Mask(MAY_BE_ARRAY),
                Declared { private: true, readonly: true, promoted: false },
                None,
            );
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &["resources"]);
            for (name, slot) in [("from", 0), ("issubsetof", 1), ("equals", 1)] {
                if let Some(info) = engine::arg_info(class, name) {
                    engine::set_class_type(&mut info[slot], NAME);
                }
            }
        })
        .register()
}

// The crate rejects every non-string with the same error. Preserve its position
// so validation still reports the first invalid entry.
fn entries(items: &ZendHashTable) -> Vec<Value> {
    engine::values(items)
        .map(|v| match v.dereference().zend_str() {
            Some(text) => Value::Str(Str::copy_from(text.as_bytes())),
            None => Value::Null,
        })
        .collect()
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\ResourceIndicators::__construct") else { return };
    let Some(resources) = engine::array_arg(ex, 1, arg) else { return };
    let Some(items) = resources.array() else { return };
    if !engine::keyed_values(items).enumerate().all(|(i, (key, _))| matches!(key,KeyRef::Index(k) if k==i as i64)) {
        return super::exception(utopia_auth::Error::InvalidResource(
            "resources must be a list of absolute URIs.".into(),
        ))
        .throw();
    }
    if let Err(e) = ResourceIndicators::from_normalized(entries(items)) {
        return super::exception(e).throw();
    }
    if let Some(this) = leaf::this(ex) {
        engine::initialize(leaf::stored(&CLASS), this, &RESOURCES, resources);
    }
}

fn from(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = engine::arg(ex, 0) else {
        return engine::too_few(ex, "Utopia\\Auth\\OAuth2\\ResourceIndicators::from", 0, 1, 2);
    };
    let Some(value) = engine::scalar_arg(ex, 1, arg, INPUT, "array|string|null") else { return };
    let audience = match engine::arg(ex, 1) {
        Some(arg) => {
            let Some(v) = engine::scalar_arg(ex, 2, arg, MAY_BE_STRING | MAY_BE_NULL, "?string") else { return };
            Some(v)
        }
        None => None,
    };
    let list;
    let input = if let Some(items) = value.array() {
        list = Array::from_list(entries(items));
        Resources::Many(&list)
    } else if let Some(s) = value.zend_str() {
        Resources::One(s.as_bytes())
    } else {
        Resources::None
    };
    let audience = audience.as_ref().and_then(Zval::zend_str).map(|s| s.as_bytes());
    let result = match ResourceIndicators::from(input, audience) {
        Ok(result) => result,
        Err(error) => return super::exception(error).throw(),
    };
    let mut table = ZendHashTable::new();
    for uri in result.to_vec() {
        if let Err(error) = table.push(engine::string(uri)) {
            return PhpException::from(error).throw();
        }
    }
    let mut resources = Zval::new();
    resources.set_hashtable(table);
    let class = leaf::stored(&CLASS);
    let mut object = ZendObject::new(class);
    engine::initialize(class, &mut object, &RESOURCES, resources);
    retval.set_object(&mut object);
}

fn stored(ex: &mut ExecuteData) -> Option<Zval> {
    engine::get(leaf::stored(&CLASS), leaf::this(ex)?, &RESOURCES)
}

fn to_array(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(values) = stored(ex) {
        *retval = values;
    }
}

fn audience(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\ResourceIndicators::audience") else { return };
    let Some(default) = engine::str_zval_arg(ex, 1, arg) else { return };
    let Some(values) = stored(ex) else { return };
    if values.array().is_some_and(|a| a.is_empty()) {
        let mut table = ZendHashTable::new();
        if let Err(error) = table.push(default) {
            return PhpException::from(error).throw();
        }
        retval.set_hashtable(table);
    } else {
        *retval = values;
    }
}

fn subset(ex: &mut ExecuteData, retval: &mut Zval) {
    compare(ex, retval, "Utopia\\Auth\\OAuth2\\ResourceIndicators::isSubsetOf", false);
}
fn equals(ex: &mut ExecuteData, retval: &mut Zval) {
    compare(ex, retval, "Utopia\\Auth\\OAuth2\\ResourceIndicators::equals", true);
}
fn compare(ex: &mut ExecuteData, retval: &mut Zval, method: &str, equal: bool) {
    let Some(arg) = leaf::value_arg(ex, method) else { return };
    let class = leaf::stored(&CLASS);
    if !arg.object().is_some_and(|o| o.instance_of(class)) {
        return engine::type_error(ex, 1, NAME, arg);
    }
    let Some(other) = arg.object_mut() else { return };
    let Some(right) = engine::get(class, other, &RESOURCES) else { return };
    let Some(left) = stored(ex) else { return };
    let (Some(a), Some(b)) = (left.array(), right.array()) else { return };
    // The constructor enforces distinct strings, so equal sets have equal sizes.
    retval.set_bool(
        (!equal || a.len() == b.len()) && engine::values(a).all(|x| engine::values(b).any(|y| engine::identical(x, y))),
    );
}
fn valid(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\ResourceIndicators::isValid") else { return };
    let Some(value) = engine::str_zval_arg(ex, 1, arg) else { return };
    let Some(text) = value.zend_str() else { return };
    retval.set_bool(
        !text.as_bytes().is_empty() && ResourceIndicators::from(Resources::One(text.as_bytes()), None).is_ok(),
    );
}
