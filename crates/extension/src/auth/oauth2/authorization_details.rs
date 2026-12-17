//! OAuth2 authorization details (RFC 9396).
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::error::Error;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendCallable, ZendHashTable, ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_auth::oauth2::AuthorizationDetails;

use crate::classes::engine::{
    self, Declared, Key, KeyRef, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_NULL, MAY_BE_STRING, Property, PropertyType,
};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

const NAME: &str = "Utopia\\Auth\\OAuth2\\AuthorizationDetails";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static ENTRIES: Property = Property::new("entries");
const CALLABLE: u32 = 1 << ext_php_rs::ffi::IS_CALLABLE;
const WILDCARD: leaf::Param = ("wildcard", MAY_BE_STRING | MAY_BE_NULL, Some("null"));
const METHODS: &[Method] = &[
    Method { name: "__construct", handler: guarded!(construct), flags: PUBLIC, params: leaf::VALUE_MIXED, returns: 0 },
    Method {
        name: "grants",
        handler: guarded!(grants),
        flags: PUBLIC,
        params: &[
            ("type", MAY_BE_STRING, None),
            ("value", MAY_BE_STRING, None),
            ("field", MAY_BE_STRING, None),
            WILDCARD,
        ],
        returns: MAY_BE_BOOL,
    },
    Method {
        name: "restrict",
        handler: guarded!(restrict),
        flags: PUBLIC,
        params: &[("field", MAY_BE_STRING, None), ("resolver", CALLABLE, None), WILDCARD],
        returns: leaf::CLASS,
    },
    Method { name: "toArray", handler: guarded!(to_array), flags: PUBLIC, params: &[], returns: MAY_BE_ARRAY },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .registration(|class, tables| {
            engine::declare_property(
                class,
                &ENTRIES,
                PropertyType::Mask(MAY_BE_ARRAY),
                Declared { private: true, readonly: true, promoted: false },
                None,
            );
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &["value"]);
            if let Some(info) = engine::arg_info(class, "restrict") {
                engine::set_class_type(&mut info[0], NAME);
            }
        })
        .register()
}

fn list(value: &Zval) -> Option<&ZendHashTable> {
    let items = value.dereference().array()?;
    engine::keyed_values(items)
        .enumerate()
        .all(|(i, (key, _))| matches!(key, KeyRef::Index(k) if k == i as i64))
        .then_some(items)
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\OAuth2\\AuthorizationDetails::__construct") else { return };
    let mut entries = ZendHashTable::new();
    if let Some(items) = list(arg) {
        for entry in engine::values(items).map(Zval::dereference).filter(|v| v.array().is_some()) {
            if let Err(e) = entries.push(entry.shallow_clone()) {
                return PhpException::from(e).throw();
            }
        }
    }
    if let Some(this) = leaf::this(ex) {
        let mut value = Zval::new();
        value.set_hashtable(entries);
        engine::initialize(leaf::stored(&CLASS), this, &ENTRIES, value);
    }
}

fn stored(ex: &mut ExecuteData) -> Option<Zval> {
    engine::get(leaf::stored(&CLASS), leaf::this(ex)?, &ENTRIES)
}

fn to_array(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(entries) = stored(ex) {
        *retval = entries;
    }
}

fn bytes(v: &Zval) -> Option<&[u8]> {
    v.dereference().zend_str().map(|s| s.as_bytes())
}

fn string_arg(ex: &mut ExecuteData, index: usize) -> Option<Zval> {
    let arg = engine::arg(ex, index)?;
    engine::scalar_arg(ex, index as u32 + 1, arg, MAY_BE_STRING, "string")
}

fn wildcard_arg(ex: &mut ExecuteData, index: usize) -> Option<Zval> {
    let Some(arg) = engine::arg(ex, index) else { return Some(Zval::new()) };
    engine::scalar_arg(ex, index as u32 + 1, arg, MAY_BE_STRING | MAY_BE_NULL, "?string")
}

fn grants(ex: &mut ExecuteData, retval: &mut Zval) {
    let n = engine::args_count(ex);
    if n < 3 {
        return engine::too_few(ex, "Utopia\\Auth\\OAuth2\\AuthorizationDetails::grants", n, 3, 4);
    }
    let Some(kind) = string_arg(ex, 0) else { return };
    let Some(value) = string_arg(ex, 1) else { return };
    let Some(field) = string_arg(ex, 2) else { return };
    let Some(wildcard) = wildcard_arg(ex, 3) else { return };
    let (Some(kind), Some(value), Some(field)) = (bytes(&kind), bytes(&value), bytes(&field)) else { return };
    retval.set_bool(false);
    if kind.is_empty() || value.is_empty() || field.is_empty() {
        return;
    }
    let Some(entries) = stored(ex) else { return };
    let Some(items) = entries.array() else { return };
    let type_key = Key::of(b"type");
    let field = Key::of(field);
    retval.set_bool(engine::values(items).any(|entry| {
        engine::array_get(entry, &type_key).and_then(bytes) == Some(kind)
            && engine::array_get(entry, &field).and_then(list).is_some_and(|values| {
                AuthorizationDetails::matches(engine::values(values).filter_map(bytes), value, bytes(&wildcard))
            })
    }));
}

fn strings(items: &ZendHashTable) -> Vec<Vec<u8>> {
    engine::values(items).filter_map(bytes).map(<[u8]>::to_vec).collect()
}

fn string_array(values: &[Vec<u8>]) -> Result<Zval, Error> {
    let mut items = ZendHashTable::new();
    for value in values {
        items.push(engine::string(value))?;
    }
    let mut result = Zval::new();
    result.set_hashtable(items);
    Ok(result)
}

fn restrict(ex: &mut ExecuteData, retval: &mut Zval) {
    let n = engine::args_count(ex);
    if n < 2 {
        return engine::too_few(ex, "Utopia\\Auth\\OAuth2\\AuthorizationDetails::restrict", n, 2, 3);
    }
    let Some(field) = string_arg(ex, 0) else { return };
    let Some(arg) = engine::arg(ex, 1) else { return };
    let Ok(resolver) = ZendCallable::new(arg.dereference()) else { return engine::type_error(ex, 2, "callable", arg) };
    let Some(wildcard) = wildcard_arg(ex, 2) else { return };
    let Some(field) = bytes(&field) else { return };
    let Some(entries) = stored(ex) else { return };
    let Some(items) = entries.array() else { return };
    match resolve(items, field, resolver, bytes(&wildcard)) {
        Ok(value) => {
            let class = leaf::stored(&CLASS);
            let mut object = ZendObject::new(class);
            engine::initialize(class, &mut object, &ENTRIES, value);
            retval.set_object(&mut object);
        }
        Err(Error::ExceptionPending { .. }) => {}
        Err(e) => PhpException::from(e).throw(),
    }
}

fn resolve(
    items: &ZendHashTable,
    field: &[u8],
    resolver: ZendCallable<'_>,
    wildcard: Option<&[u8]>,
) -> Result<Zval, Error> {
    let mut entries = ZendHashTable::new();
    let type_key = Key::of(b"type");
    let field_key = Key::of(field);
    for entry in engine::values(items) {
        let Some(kind) =
            engine::array_get(entry, &type_key).and_then(bytes).filter(|kind| !kind.is_empty() && !field.is_empty())
        else {
            entries.push(entry.shallow_clone())?;
            continue;
        };
        let values = engine::array_get(entry, &field_key).and_then(list).map(strings).unwrap_or_default();
        let result = resolver.try_call(vec![&engine::string(kind), &string_array(&values)?])?;
        if result.dereference().is_null() {
            entries.push(entry.shallow_clone())?;
            continue;
        }
        let Some(allowed) = result.dereference().array() else {
            // Let PHP report the same argument error as the package.
            ZendCallable::try_from_name("array_filter")?.try_call(vec![&result])?;
            continue;
        };
        let allowed = AuthorizationDetails::narrow(values, strings(allowed), wildcard);
        if !allowed.is_empty() {
            entries.push(engine::array_with(entry, &field_key, string_array(&allowed)?))?;
        }
    }
    let mut result = Zval::new();
    result.set_hashtable(entries);
    Ok(result)
}
