//! Materialize JSON values decoded by utopia-auth as PHP arrays.
use ext_php_rs::types::{ZendHashTable, Zval};
use php_std::{Array, Value};

use crate::classes::engine::{self, Key};

pub(super) fn json_array(items: &Array) -> Zval {
    let mut table = ZendHashTable::new();
    for (key, value) in items.iter() {
        let key = match key {
            php_std::types::KeyRef::Int(i) => Key::Index(i),
            php_std::types::KeyRef::Str(name) => Key::Name(name.to_vec()),
        };
        engine::update(&mut table, &key, json_value(value));
    }
    let mut result = Zval::new();
    result.set_hashtable(table);
    result
}

pub(super) fn json_value(value: &Value) -> Zval {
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
    item
}
