//! `Utopia\Emails\Validator\Email`, `EmailCorporate`, `EmailDomain`, `EmailLocal` and
//! `EmailNotDisposable` of `packages/emails` over [`utopia_emails`]'s validators, registered by
//! default (`emails-validators`): they have no PHP implementation left.
//!
//! Built by hand like `packages/validators`' leaves ([`crate::validators::text`]): they extend
//! `Utopia\Validator\Validator`, and `Email` keeps `$allowEmpty` in the property `Email.php`
//! declares (`protected bool $allowEmpty`, assigned by the constructor), read when PHP reads it, so
//! a subclass, an object made without its constructor and a second `__construct()` behave as on
//! the PHP classes. The PHP classes parse the address with `new Utopia\Emails\Email($value)`, which
//! asks its `Utopia\Domains\Domain`; both are the extension's (`emails`, `domains`), over the same
//! crates as [`utopia_emails::Address`], so the classes here ask the crate directly.

use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::args::ArgInfoTables;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_emails::{EmailCorporate, EmailDomain, EmailLocal, EmailNotDisposable, EmailValidator};

use crate::classes::engine::{self, Literal, MAY_BE_BOOL, MAY_BE_STRING, Property, bool_arg, get, set};
use crate::classes::leaf::{
    self, Method, PUBLIC, VALUE, build, is_array, set_bool, set_literal, stored, this, type_string, value_arg,
};
use crate::libraries::Library;
use crate::panic::guarded;

/// `emails-validators`: `Utopia\Emails\Validator\*`, which extend `Utopia\Validator\Validator`.
pub const LIBRARY: Library =
    Library { name: "emails-validators", needs: &["validators"], startup: register, ..Library::NONE };

const EMAIL_NAME: &str = "Utopia\\Emails\\Validator\\Email";

static EMAIL: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static ALLOW_EMPTY: Property = Property::new("allowEmpty");

static EMAIL_DESCRIPTION: Literal = Literal::new(EmailValidator::DESCRIPTION);
static CORPORATE_DESCRIPTION: Literal = Literal::new(EmailCorporate::DESCRIPTION);
static DOMAIN_DESCRIPTION: Literal = Literal::new(EmailDomain::DESCRIPTION);
static LOCAL_DESCRIPTION: Literal = Literal::new(EmailLocal::DESCRIPTION);
static NOT_DISPOSABLE_DESCRIPTION: Literal = Literal::new(EmailNotDisposable::DESCRIPTION);

/// A string argument's bytes, when it is a string (`is_string($value)`).
#[inline]
fn bytes(value: &Zval) -> Option<&[u8]> {
    value.dereference().zend_str().map(|s| s.as_bytes())
}

const EMAIL_METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(email_construct),
        flags: PUBLIC,
        params: &[("allowEmpty", MAY_BE_BOOL, Some("false"))],
        returns: 0,
    },
    Method {
        name: "getDescription",
        handler: guarded!(email_description),
        flags: PUBLIC,
        params: &[],
        returns: MAY_BE_STRING,
    },
    Method { name: "isValid", handler: guarded!(email_is_valid), flags: PUBLIC, params: VALUE, returns: MAY_BE_BOOL },
    Method { name: "isArray", handler: guarded!(is_array), flags: PUBLIC, params: &[], returns: MAY_BE_BOOL },
    Method { name: "getType", handler: guarded!(type_string), flags: PUBLIC, params: &[], returns: MAY_BE_STRING },
];

fn email_register(class: &'static mut ClassEntry, tables: ArgInfoTables) {
    // `protected bool $allowEmpty;`, declared in the body: uninitialized until the constructor runs.
    engine::declare_uninitialized(class, &ALLOW_EMPTY, MAY_BE_BOOL);
    EMAIL.store(class, Ordering::Release);
    leaf::patch(class, EMAIL_METHODS, tables, &["allowEmpty"]);
}

/// `__construct(bool $allowEmpty = false)`: `$this->allowEmpty = $allowEmpty`.
fn email_construct(ex: &mut ExecuteData, _: &mut Zval) {
    let allow_empty = match engine::arg(ex, 0) {
        Some(arg) => match bool_arg(ex, 1, arg) {
            Some(allow_empty) => allow_empty,
            None => return,
        },
        None => false,
    };
    if let Some(this) = this(ex) {
        let mut value = Zval::new();
        value.set_bool(allow_empty);
        set(stored(&EMAIL), this, &ALLOW_EMPTY, value);
    }
}

fn email_description(_: &mut ExecuteData, retval: &mut Zval) {
    set_literal(retval, &EMAIL_DESCRIPTION);
}

fn email_is_valid(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(value) = value_arg(ex, "Utopia\\Emails\\Validator\\Email::isValid") else { return };
    let Some(subject) = bytes(value) else {
        set_bool(retval, false);
        return;
    };
    // `$this->allowEmpty && strlen($value) === 0`: PHP reads the property for every string.
    let Some(this) = this(ex) else { return };
    let Some(allow_empty) = get(stored(&EMAIL), this, &ALLOW_EMPTY) else { return };
    set_bool(retval, EmailValidator::new(engine::truthy(&allow_empty)).is_valid_address(subject));
}

/// A validator of `packages/emails` with no constructor and no state: its description and its
/// `isValid()`, in `<Name>.php`'s method order.
macro_rules! stateless {
    ($name:literal, $methods:ident, $description:ident, $literal:ident, $is_valid:ident, $validator:expr) => {
        const $methods: &[Method] = &[
            Method {
                name: "getDescription",
                handler: guarded!($description),
                flags: PUBLIC,
                params: &[],
                returns: MAY_BE_STRING,
            },
            Method {
                name: "isValid",
                handler: guarded!($is_valid),
                flags: PUBLIC,
                params: VALUE,
                returns: MAY_BE_BOOL,
            },
            Method { name: "isArray", handler: guarded!(is_array), flags: PUBLIC, params: &[], returns: MAY_BE_BOOL },
            Method {
                name: "getType",
                handler: guarded!(type_string),
                flags: PUBLIC,
                params: &[],
                returns: MAY_BE_STRING,
            },
        ];

        fn $description(_: &mut ExecuteData, retval: &mut Zval) {
            set_literal(retval, &$literal);
        }

        fn $is_valid(ex: &mut ExecuteData, retval: &mut Zval) {
            let Some(value) = value_arg(ex, concat!("Utopia\\Emails\\Validator\\", $name, "::isValid")) else {
                return;
            };
            set_bool(retval, bytes(value).is_some_and(|subject| $validator.is_valid_address(subject)));
        }
    };
}

stateless!(
    "EmailCorporate",
    CORPORATE_METHODS,
    corporate_description,
    CORPORATE_DESCRIPTION,
    corporate_is_valid,
    EmailCorporate
);
stateless!("EmailDomain", DOMAIN_METHODS, domain_description, DOMAIN_DESCRIPTION, domain_is_valid, EmailDomain);
stateless!("EmailLocal", LOCAL_METHODS, local_description, LOCAL_DESCRIPTION, local_is_valid, EmailLocal);
stateless!(
    "EmailNotDisposable",
    NOT_DISPOSABLE_METHODS,
    not_disposable_description,
    NOT_DISPOSABLE_DESCRIPTION,
    not_disposable_is_valid,
    EmailNotDisposable
);

fn corporate_register(class: &'static mut ClassEntry, tables: ArgInfoTables) {
    leaf::patch(class, CORPORATE_METHODS, tables, &[]);
}

fn domain_register(class: &'static mut ClassEntry, tables: ArgInfoTables) {
    leaf::patch(class, DOMAIN_METHODS, tables, &[]);
}

fn local_register(class: &'static mut ClassEntry, tables: ArgInfoTables) {
    leaf::patch(class, LOCAL_METHODS, tables, &[]);
}

fn not_disposable_register(class: &'static mut ClassEntry, tables: ArgInfoTables) {
    leaf::patch(class, NOT_DISPOSABLE_METHODS, tables, &[]);
}

/// Registers the five classes, which extend `Utopia\Validator\Validator`. Called from the module's
/// startup (MINIT), after the base.
pub fn register() -> ext_php_rs::error::Result<()> {
    engine::intern(&[
        &EMAIL_DESCRIPTION,
        &CORPORATE_DESCRIPTION,
        &DOMAIN_DESCRIPTION,
        &LOCAL_DESCRIPTION,
        &NOT_DISPOSABLE_DESCRIPTION,
    ]);
    let base = (crate::validators::base_class as fn() -> &'static ClassEntry, crate::validators::BASE);
    build(EMAIL_NAME, base, EMAIL_METHODS, email_register)?;
    build("Utopia\\Emails\\Validator\\EmailCorporate", base, CORPORATE_METHODS, corporate_register)?;
    build("Utopia\\Emails\\Validator\\EmailDomain", base, DOMAIN_METHODS, domain_register)?;
    build("Utopia\\Emails\\Validator\\EmailLocal", base, LOCAL_METHODS, local_register)?;
    build("Utopia\\Emails\\Validator\\EmailNotDisposable", base, NOT_DISPOSABLE_METHODS, not_disposable_register)
}
