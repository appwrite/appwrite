//! A proof keeps its selected PHP Hash instance, including any user overrides.
mod lengths;
mod phrase;

use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};

use crate::classes::engine::{
    self, Callee, Declared, MAY_BE_BOOL, MAY_BE_STATIC, MAY_BE_STRING, Property, PropertyType,
};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

const NAME: &str = "Utopia\\Auth\\Proof";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static HASHER: Property = Property::new("hash");
static HASH: Callee = Callee::new("hash");
static VERIFY: Callee = Callee::new("verify");

const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: PUBLIC,
        params: &[("hash", leaf::CLASS, Some("new \\Utopia\\Auth\\Hashes\\Argon2()"))],
        returns: 0,
    },
    Method {
        name: "setHash",
        handler: guarded!(set_hash),
        flags: PUBLIC,
        params: &[("hash", leaf::CLASS, None)],
        returns: MAY_BE_STATIC,
    },
    Method { name: "getHash", handler: guarded!(get_hash), flags: PUBLIC, params: &[], returns: leaf::CLASS },
    Method {
        name: "hash",
        handler: guarded!(hash),
        flags: PUBLIC,
        params: &[("proof", MAY_BE_STRING, None)],
        returns: MAY_BE_STRING,
    },
    Method {
        name: "verify",
        handler: guarded!(verify),
        flags: PUBLIC,
        params: &[("proof", MAY_BE_STRING, None), ("hash", MAY_BE_STRING, None)],
        returns: MAY_BE_BOOL,
    },
];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .flags(ClassFlags::Abstract)
        .method(
            super::abstract_method("generate", vec![], DataType::String),
            MethodFlags::Public | MethodFlags::Abstract,
        )
        .registration(|class, tables| {
            HASH.intern();
            VERIFY.intern();
            engine::declare_property(
                class,
                &HASHER,
                PropertyType::Class { name: super::BASE, nullable: false },
                Declared { private: false, readonly: false, promoted: true },
                None,
            );
            CLASS.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &[]);
            for (method, index) in [("__construct", 1), ("sethash", 1), ("gethash", 0)] {
                if let Some(info) = engine::arg_info(class, method) {
                    engine::set_class_type(&mut info[index], super::BASE);
                }
            }
        })
        .register()?;
    lengths::register()?;
    phrase::register()
}

fn hash_arg(ex: &mut ExecuteData, arg: &Zval) -> Option<Zval> {
    let value = arg.dereference();
    if !value.object().is_some_and(|o| o.instance_of(super::base_class())) {
        engine::type_error(ex, 1, super::BASE, value);
        return None;
    }
    Some(value.shallow_clone())
}

fn default_hash() -> Option<Zval> {
    let class = ClassEntry::try_find("Utopia\\Auth\\Hashes\\Argon2").expect("hashes registered before proofs");
    let mut object = ZendObject::new(class);
    engine::call_own_method(&mut object, "__construct", &[])?;
    let mut value = Zval::new();
    value.set_object(&mut object);
    Some(value)
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let hash = if let Some(arg) = engine::arg(ex, 0) {
        let Some(value) = hash_arg(ex, arg) else { return };
        value
    } else {
        let Some(value) = default_hash() else { return };
        value
    };
    if let Some(this) = leaf::this(ex) {
        engine::set(leaf::stored(&CLASS), this, &HASHER, hash);
    }
}

fn set_hash(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\Proof::setHash") else { return };
    let Some(value) = hash_arg(ex, arg) else { return };
    let Some(this) = leaf::this(ex) else { return };
    engine::set(leaf::stored(&CLASS), this, &HASHER, value);
    if !engine::has_exception() {
        retval.set_object(this);
    }
}

fn selected(ex: &mut ExecuteData) -> Option<Zval> {
    engine::get(leaf::stored(&CLASS), leaf::this(ex)?, &HASHER)
}

fn get_hash(ex: &mut ExecuteData, retval: &mut Zval) {
    if let Some(value) = selected(ex) {
        *retval = value;
    }
}

fn hash(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Auth\\Proof::hash") else { return };
    let Some(proof) = engine::str_zval_arg(ex, 1, arg) else { return };
    let Some(value) = selected(ex) else { return };
    if let Some(result) = engine::call_method(&value, &HASH, &[&proof]) {
        *retval = result;
    }
}

fn verify(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some((proof, hash)) = super::string_pair(ex, "Utopia\\Auth\\Proof::verify") else { return };
    let Some(value) = selected(ex) else { return };
    if let Some(result) = engine::call_method(&value, &VERIFY, &[&proof, &hash]) {
        *retval = result;
    }
}
