//! PHP-visible Store state, with the crate's base64 JSON decoder.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData, ExecutorGlobals};
use php_std::types::KeyRef;
use utopia_auth::Store;

use crate::classes::engine::{
    self, Key, MAY_BE_ANY, MAY_BE_ARRAY, MAY_BE_NULL, MAY_BE_STATIC, MAY_BE_STRING, Property,
};
use crate::classes::leaf::{self, Method, PUBLIC, this};
use crate::panic::guarded;

const NAME: &str = "Utopia\\Auth\\Store";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static DATA: Property = Property::new("data");
static KEY: Property = Property::new("key");
const NULLABLE: u32 = MAY_BE_STRING | MAY_BE_NULL;

const METHODS: &[Method] = &[
    Method {
        name: "getProperty",
        handler: guarded!(get_property),
        flags: PUBLIC,
        params: &[("key", MAY_BE_STRING, None), ("default", MAY_BE_ANY, Some("null"))],
        returns: MAY_BE_ANY,
    },
    Method {
        name: "setProperty",
        handler: guarded!(set_property),
        flags: PUBLIC,
        params: &[("key", MAY_BE_STRING, None), ("value", MAY_BE_ANY, None)],
        returns: MAY_BE_STATIC,
    },
    Method { name: "getKey", handler: guarded!(get_key), flags: PUBLIC, params: &[], returns: NULLABLE },
    Method {
        name: "setKey",
        handler: guarded!(set_key),
        flags: PUBLIC,
        params: &[("key", NULLABLE, None)],
        returns: MAY_BE_STATIC,
    },
    Method { name: "encode", handler: guarded!(encode), flags: PUBLIC, params: &[], returns: MAY_BE_STRING },
    Method {
        name: "decode",
        handler: guarded!(decode),
        flags: PUBLIC,
        params: &[("data", MAY_BE_STRING, None)],
        returns: MAY_BE_STATIC,
    },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .registration(|class, tables| {
            engine::declare(class, &DATA, MAY_BE_ARRAY, Some(engine::empty_array()));
            engine::declare(class, &KEY, NULLABLE, Some(Zval::new()));
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &[]);
        })
        .register()
}

fn get_property(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = engine::arg(ex, 0) else { return engine::too_few(ex, "Utopia\\Auth\\Store::getProperty", 0, 1, 2) };
    let Some(key) = engine::str_arg(ex, 1, arg) else { return };
    let Some(object) = this(ex) else { return };
    let Some(data) = engine::get(leaf::stored(&CLASS), object, &DATA) else { return };
    if let Some(value) = engine::array_get(&data, &Key::of(&key)).filter(|v| !v.is_null()) {
        *retval = value.shallow_clone();
    } else if let Some(default) = engine::arg(ex, 1) {
        *retval = default.dereference().shallow_clone();
    }
}

fn put(object: &mut ZendObject, key: &Key, value: Zval) -> Option<()> {
    let class = leaf::stored(&CLASS);
    if let Some(table) = engine::array_slot(class, object, &DATA) {
        engine::update(table, key, value);
    } else {
        let data = engine::get(class, object, &DATA)?;
        engine::set(class, object, &DATA, engine::array_with(&data, key, value));
    }
    (!engine::has_exception()).then_some(())
}

fn set_property(ex: &mut ExecuteData, retval: &mut Zval) {
    let n = engine::args_count(ex);
    if n < 2 {
        return engine::too_few(ex, "Utopia\\Auth\\Store::setProperty", n, 2, 2);
    }
    let Some(arg) = engine::arg(ex, 0) else { return };
    let Some(key) = engine::str_arg(ex, 1, arg) else { return };
    let Some(value) = engine::arg(ex, 1) else { return };
    let Some(object) = this(ex) else { return };
    if put(object, &Key::of(&key), value.dereference().shallow_clone()).is_some() {
        retval.set_object(object);
    }
}

fn get_key(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(object) = this(ex) else { return };
    if let Some(value) = engine::get(leaf::stored(&CLASS), object, &KEY) {
        *retval = value;
    }
}

fn set_key(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\Store::setKey") else { return };
    let Some(key) = engine::scalar_arg(ex, 1, arg, NULLABLE, "?string") else { return };
    let Some(object) = this(ex) else { return };
    engine::set(leaf::stored(&CLASS), object, &KEY, key);
    if !engine::has_exception() {
        retval.set_object(object);
    }
}

fn encode(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(object) = this(ex) else { return };
    let Some(data) = engine::get(leaf::stored(&CLASS), object, &DATA) else { return };
    // PHP's encoder invokes JsonSerializable and throws the original JsonException.
    let mut flags = Zval::new();
    flags.set_long(4_194_304); // JSON_THROW_ON_ERROR
    let Some(json) = engine::call("json_encode", &[&data, &flags]) else { return };
    if let Some(text) = json.zend_str() {
        *retval = engine::string(php_std::encoding::base64_encode(text.as_bytes()).as_bytes());
    }
}

fn decode(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\Store::decode") else { return };
    let Some(data) = engine::str_zval_arg(ex, 1, arg) else { return };
    let Some(text) = data.zend_str() else { return };
    let mut decoded = Store::new();
    decoded.decode(text.as_bytes());
    let Some(object) = this(ex) else { return };
    let native = super::exact(object, leaf::stored(&CLASS));
    for (key, value) in decoded.properties().iter() {
        let value = super::json::json_value(value);
        let key = match key {
            KeyRef::Int(i) => Key::Index(i),
            KeyRef::Str(s) => Key::Name(s.to_vec()),
        };
        if native {
            if put(object, &key, value).is_none() {
                return;
            }
        } else {
            // The PHP file makes a weak call, so list indexes reach overrides as strings.
            let name = match key {
                Key::Index(i) => engine::string(i.to_string().as_bytes()),
                Key::Name(bytes) => engine::string(&bytes),
            };
            if engine::call_own_method(object, "setProperty", &[&name, &value]).is_none() {
                // PHP's JsonException catch also covers the setter loop.
                let is_json_error = ClassEntry::try_find("JsonException").is_some_and(|json| {
                    ExecutorGlobals::get().exception().is_some_and(|error| error.instance_of(json))
                });
                if is_json_error {
                    ExecutorGlobals::clear_exception();
                    break;
                }
                return;
            }
        }
    }
    retval.set_object(object);
}
