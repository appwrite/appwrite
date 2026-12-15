//! `int`, `float` and `bool` arguments of `#[php_class]` methods, coerced as a userland parameter of
//! that type is, by the engine's own rules (`zend_parse_arg_*_slow`, as the hand-built handlers'
//! `engine::long_arg` uses): outside `strict_types` a scalar converts with PHP's deprecations and
//! warnings, a `strict_types` caller gets no conversion, and `null` is a `TypeError` (a nullable
//! parameter takes an `Option` around it).

use ext_php_rs::convert::{FromZval, StubLiteral};
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;

use crate::classes::engine::has_exception;
use crate::ffi::{zend_parse_arg_bool_slow, zend_parse_arg_double_slow, zend_parse_arg_long_slow};

/// The position the engine's parsers are told the argument has. They use it only in the
/// deprecation for a `null` argument, which never reaches them here.
const POSITION: u32 = 1;

/// An `int` argument.
#[derive(Clone, Copy)]
pub struct Int(pub i64);

impl StubLiteral for Int {
    fn stub_literal(&self) -> String {
        self.0.to_string()
    }
}

impl FromZval<'_> for Int {
    const TYPE: DataType = DataType::Long;

    fn from_zval(zval: &Zval) -> Option<Self> {
        if let Some(long) = zval.long() {
            return Some(Self(long));
        }
        let mut long = 0;
        // SAFETY: a live zval and a valid destination.
        let parsed = !zval.is_null() && unsafe { zend_parse_arg_long_slow(zval, &raw mut long, POSITION) };
        (parsed && !has_exception()).then_some(Self(long))
    }
}

/// A `float` argument.
#[derive(Clone, Copy)]
pub struct Float(pub f64);

impl StubLiteral for Float {
    fn stub_literal(&self) -> String {
        self.0.to_string()
    }
}

impl FromZval<'_> for Float {
    const TYPE: DataType = DataType::Double;

    fn from_zval(zval: &Zval) -> Option<Self> {
        if let Some(double) = zval.double() {
            return Some(Self(double));
        }
        let mut double = 0.0;
        // SAFETY: a live zval and a valid destination.
        let parsed = !zval.is_null() && unsafe { zend_parse_arg_double_slow(zval, &raw mut double, POSITION) };
        (parsed && !has_exception()).then_some(Self(double))
    }
}

/// A `bool` argument.
#[derive(Clone, Copy)]
pub struct Bool(pub bool);

impl StubLiteral for Bool {
    fn stub_literal(&self) -> String {
        self.0.to_string()
    }
}

impl FromZval<'_> for Bool {
    const TYPE: DataType = DataType::Bool;

    fn from_zval(zval: &Zval) -> Option<Self> {
        if let Some(bool) = zval.bool() {
            return Some(Self(bool));
        }
        let mut bool = false;
        // SAFETY: a live zval and a valid destination.
        let parsed = !zval.is_null() && unsafe { zend_parse_arg_bool_slow(zval, &raw mut bool, POSITION) };
        (parsed && !has_exception()).then_some(Self(bool))
    }
}
