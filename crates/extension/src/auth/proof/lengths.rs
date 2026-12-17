//! Numeric codes and hexadecimal tokens have the same PHP methods and property layout.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_auth::random::{ProofFormat, RandomError};

use crate::classes::engine::{self, MAY_BE_LONG, MAY_BE_STATIC, MAY_BE_STRING, Property};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

struct Binding {
    name: &'static str,
    format: ProofFormat,
    class: AtomicPtr<ClassEntry>,
    length: Property,
}

static CODE: Binding = Binding::new("Utopia\\Auth\\Proofs\\Code", ProofFormat::Code);
static TOKEN: Binding = Binding::new("Utopia\\Auth\\Proofs\\Token", ProofFormat::Token);

impl Binding {
    const fn new(name: &'static str, format: ProofFormat) -> Self {
        Self { name, format, class: AtomicPtr::new(std::ptr::null_mut()), length: Property::new("length") }
    }

    fn set(&self, ex: &mut ExecuteData, retval: &mut Zval, constructor: bool) {
        let length = if let Some(arg) = engine::arg(ex, 0) {
            let Some(length) = engine::long_arg(ex, 1, arg) else { return };
            length
        } else if constructor {
            self.format.default_length()
        } else {
            return engine::too_few(ex, &format!("{}::setLength", self.name), 0, 1, 1);
        };
        let Some(this) = leaf::this(ex) else { return };
        if constructor {
            let Some(hash) = super::default_hash() else { return };
            engine::set(leaf::stored(&super::CLASS), this, &super::HASHER, hash);
            if engine::has_exception() {
                return;
            }
        }
        if let Err(message) = self.format.check(length) {
            return crate::auth::fail("Exception", message);
        }
        let mut value = Zval::new();
        value.set_long(length);
        engine::set(leaf::stored(&self.class), this, &self.length, value);
        if !constructor && !engine::has_exception() {
            retval.set_object(this);
        }
    }

    fn length(&self, ex: &mut ExecuteData) -> Option<Zval> {
        engine::get(leaf::stored(&self.class), leaf::this(ex)?, &self.length)
    }

    fn get(&self, ex: &mut ExecuteData, retval: &mut Zval) {
        if let Some(value) = self.length(ex) {
            *retval = value;
        }
    }

    fn generate(&self, ex: &mut ExecuteData, retval: &mut Zval) {
        let Some(length) = self.length(ex).and_then(|v| v.long()) else { return };
        let length = usize::try_from(length).unwrap_or_default();
        match self.format.generate(length) {
            Ok(bytes) => *retval = engine::string(&bytes),
            Err(_) => crate::auth::fail("Random\\RandomException", RandomError::MESSAGE),
        }
    }
}

fn base() -> &'static ClassEntry {
    leaf::stored(&super::CLASS)
}

macro_rules! register_format {
    ($binding:ident, $default:literal) => {{
        const METHODS: &[Method] = &[
            Method {
                name: "__construct",
                handler: guarded!(|ex, ret| $binding.set(ex, ret, true)),
                flags: PUBLIC,
                params: &[("length", MAY_BE_LONG, Some($default))],
                returns: 0,
            },
            Method {
                name: "getLength",
                handler: guarded!(|ex, ret| $binding.get(ex, ret)),
                flags: PUBLIC,
                params: &[],
                returns: MAY_BE_LONG,
            },
            Method {
                name: "setLength",
                handler: guarded!(|ex, ret| $binding.set(ex, ret, false)),
                flags: PUBLIC,
                params: &[("length", MAY_BE_LONG, None)],
                returns: MAY_BE_STATIC,
            },
            Method {
                name: "generate",
                handler: guarded!(|ex, ret| $binding.generate(ex, ret)),
                flags: PUBLIC,
                params: &[],
                returns: MAY_BE_STRING,
            },
        ];
        leaf::build($binding.name, (base, super::NAME), METHODS, |class, tables| {
            engine::declare_uninitialized(class, &$binding.length, MAY_BE_LONG);
            $binding.class.store(class, Ordering::Release);
            leaf::patch(class, METHODS, tables, &["length"]);
        })
    }};
}

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    register_format!(CODE, "6")?;
    register_format!(TOKEN, "256")
}
