//! Query exceptions keep Zend's message, previous throwable and stack trace.
//! The package accepts string codes in addition to the integer Exception takes.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use utopia_query::Code;

use crate::classes::engine::{self, MAY_BE_LONG, MAY_BE_NULL, MAY_BE_STRING};
use crate::classes::leaf;
use crate::panic::guarded;

const BASE: &str = "Utopia\\Query\\Exception";
const CODE: u32 = MAY_BE_LONG | MAY_BE_STRING;
static EXCEPTION: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static VALIDATION: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());

fn base() -> &'static ClassEntry {
    leaf::stored(&EXCEPTION)
}

pub(super) fn validation() -> &'static ClassEntry {
    leaf::stored(&VALIDATION)
}

const METHODS: &[leaf::Method] = &[leaf::Method {
    name: "__construct",
    handler: guarded!(construct),
    flags: leaf::PUBLIC,
    params: &[("message", MAY_BE_STRING, None), ("code", CODE, Some("0")), ("previous", leaf::CLASS, Some("null"))],
    returns: 0,
}];

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::build(BASE, (ce::exception, "Exception"), METHODS, |class, tables| {
        leaf::patch(class, METHODS, tables, &["message", "code", "previous"]);
        let info = engine::arg_info(class, "__construct").expect("query exception constructor");
        engine::set_class_type(&mut info[3], "Throwable");
        info[3].type_.type_mask |= MAY_BE_NULL;
        EXCEPTION.store(class, Ordering::Release);
    })?;
    leaf::build("Utopia\\Query\\Exception\\ValidationException", (base, BASE), &[], |class, tables| {
        VALIDATION.store(class, Ordering::Release);
        Box::leak(tables);
    })?;
    leaf::build("Utopia\\Query\\Exception\\UnsupportedException", (base, BASE), &[], |_, tables| {
        Box::leak(tables);
    })
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some(arg) = engine::arg(ex, 0) else {
        engine::too_few(ex, "Utopia\\Query\\Exception::__construct", 0, 1, 3);
        return;
    };
    let Some(message) = engine::str_zval_arg(ex, 1, arg) else { return };
    let mut code = Zval::new();
    let number = if let Some(arg) = engine::arg(ex, 1) {
        let Some(value) = engine::scalar_arg(ex, 2, arg, CODE, "string|int") else { return };
        // Invalid UTF-8 cannot be a numeric string.
        value.long().unwrap_or_else(|| Code::from(value.str().unwrap_or_default()).0)
    } else {
        0
    };
    code.set_long(number);
    let mut previous = Zval::new();
    if let Some(arg) = engine::arg(ex, 2) {
        let arg = arg.dereference();
        if !arg.is_null() && !arg.object().is_some_and(|object| object.instance_of(ce::throwable())) {
            engine::type_error(ex, 3, "?Throwable", arg);
            return;
        }
        previous = arg.shallow_clone();
    }
    let this = leaf::this(ex).expect("query exception instance");
    crate::emails::construct_exception(this, &mut [message, code, previous]);
}
