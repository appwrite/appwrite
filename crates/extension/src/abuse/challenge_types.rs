//! Challenge values only. PHP owns subclass dispatch and the original binary strings.
mod results;
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::builders::EnumBuilder;
use ext_php_rs::enum_::{Discriminant, EnumCase};
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_abuse::Status;

use super::arguments;
use crate::classes::engine::{self, MAY_BE_LONG, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf::{self, Method};
use crate::libraries::Library;
use crate::panic::guarded;

pub const LIBRARY: Library =
    Library { name: "abuse-challenge-types", switchable: true, startup: register, ..Library::NONE };
const TOKEN: &str = "Utopia\\Abuse\\Challenge\\Token";
const PROOF: &str = "Utopia\\Abuse\\Challenge\\ProofOfWork\\Token";

static BASE: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static CHILD: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static VALUE: Property = Property::new("value");
static NONCE: Property = Property::new("nonce");
static DIFFICULTY: Property = Property::new("difficulty");

const TOKEN_METHODS: &[Method] = &[Method {
    name: "__construct",
    handler: guarded!(token),
    flags: leaf::PUBLIC,
    params: &[("value", MAY_BE_STRING, None)],
    returns: 0,
}];
const PROOF_METHODS: &[Method] = &[Method {
    name: "__construct",
    handler: guarded!(proof),
    flags: leaf::PUBLIC,
    params: &[("value", MAY_BE_STRING, None), ("nonce", MAY_BE_STRING, None), ("difficulty", MAY_BE_LONG, None)],
    returns: 0,
}];

fn base() -> &'static ClassEntry {
    leaf::stored(&BASE)
}

const fn case(name: &'static str, status: Status) -> EnumCase {
    EnumCase { name, discriminant: Some(Discriminant::String(status.as_str())), docs: &[] }
}

fn register() -> ext_php_rs::error::Result<()> {
    static CASES: [EnumCase; 6] = [
        case("Valid", Status::Valid),
        case("InvalidToken", Status::InvalidToken),
        case("BindingMismatch", Status::BindingMismatch),
        case("Rejected", Status::Rejected),
        case("Replay", Status::Replay),
        case("Unavailable", Status::Unavailable),
    ];
    let mut status = EnumBuilder::new("Utopia\\Abuse\\Challenge\\Status");
    for item in &CASES {
        status = status.case(item);
    }
    status
        .registration(|class, tables| {
            class.ce_flags |= ClassFlags::Final.bits();
            Box::leak(tables);
        })
        .register()?;

    let flags = ClassFlags::ReadonlyClass | ClassFlags::NoDynamicProperties;
    leaf::class(TOKEN, TOKEN_METHODS)
        .flags(flags)
        .registration(|class, tables| {
            leaf::patch(class, TOKEN_METHODS, tables, &[]);
            engine::declare_public_readonly(class, &VALUE, PropertyType::Mask(MAY_BE_STRING));
            BASE.store(class, Ordering::Release);
        })
        .register()?;
    leaf::class(PROOF, PROOF_METHODS)
        .extends((base, TOKEN))
        .flags(flags | ClassFlags::Final)
        .registration(|class, tables| {
            leaf::patch(class, PROOF_METHODS, tables, &["value"]);
            engine::declare_public_readonly(class, &NONCE, PropertyType::Mask(MAY_BE_STRING));
            engine::declare_public_readonly(class, &DIFFICULTY, PropertyType::Mask(MAY_BE_LONG));
            CHILD.store(class, Ordering::Release);
        })
        .register()?;
    results::register()
}

fn token(ex: &mut ExecuteData, _: &mut Zval) {
    let Some([value]) = arguments(ex, TOKEN, &TOKEN_METHODS[0]) else { return };
    engine::initialize(base(), leaf::this(ex).expect("token"), &VALUE, value);
}

fn proof(ex: &mut ExecuteData, _: &mut Zval) {
    let Some([value, nonce, difficulty]) = arguments(ex, PROOF, &PROOF_METHODS[0]) else { return };
    let this = leaf::this(ex).expect("proof token");
    // Promoted properties are assigned before the parent constructor runs.
    let child = leaf::stored(&CHILD);
    engine::initialize(child, this, &NONCE, nonce);
    if !engine::has_exception() {
        engine::initialize(child, this, &DIFFICULTY, difficulty);
    }
    // The final child inherits the public value slot unchanged.
    if !engine::has_exception() {
        engine::initialize(child, this, &VALUE, value);
    }
}
