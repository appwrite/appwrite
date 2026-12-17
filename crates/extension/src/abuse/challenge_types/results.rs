//! Challenge outcomes retain PHP claims and the original Throwable.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use utopia_abuse::Status;

use crate::classes::engine::{self, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_LONG, MAY_BE_NULL, Property, PropertyType};
use crate::classes::leaf::{self, Method};
use crate::panic::guarded;

const BASE: &str = r"Utopia\Abuse\Challenge\Result";
const PROOF: &str = r"Utopia\Abuse\Challenge\ProofOfWork\Result";
const STATUS: &str = r"Utopia\Abuse\Challenge\Status";
static PARENT: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static CHILD: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static STATE: Property = Property::new("status");
static CLAIMS: Property = Property::new("claims");
static ERROR: Property = Property::new("error");
static DIFFICULTY: Property = Property::new("difficulty");
static ELAPSED: Property = Property::new("elapsedMs");

const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PUBLIC,
        params: &[
            ("status", leaf::CLASS, None),
            ("claims", MAY_BE_ARRAY, Some("[]")),
            ("error", leaf::CLASS, Some("null")),
        ],
        returns: 0,
    },
    Method { name: "isValid", handler: guarded!(is_valid), flags: leaf::PUBLIC, params: &[], returns: MAY_BE_BOOL },
];
const PROOF_METHODS: &[Method] = &[Method {
    name: "__construct",
    handler: guarded!(proof),
    flags: leaf::PUBLIC,
    params: &[
        ("status", leaf::CLASS, None),
        ("claims", MAY_BE_ARRAY, Some("[]")),
        ("difficulty", MAY_BE_LONG, Some("0")),
        ("elapsedMs", MAY_BE_LONG, Some("0")),
        ("error", leaf::CLASS, Some("null")),
    ],
    returns: 0,
}];

fn parent() -> &'static ClassEntry {
    leaf::stored(&PARENT)
}

fn types(class: &ClassEntry, last: usize) {
    let info = engine::arg_info(class, "__construct").expect("challenge constructor");
    engine::set_class_type(&mut info[1], STATUS);
    engine::set_class_type(&mut info[last], "Throwable");
    info[last].type_.type_mask |= MAY_BE_NULL;
}

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    let flags = ClassFlags::ReadonlyClass | ClassFlags::NoDynamicProperties;
    leaf::class(BASE, METHODS)
        .flags(flags)
        .registration(|class, tables| {
            leaf::patch(class, METHODS, tables, &[]);
            types(class, 3);
            engine::declare_public_readonly(class, &STATE, PropertyType::Class { name: STATUS, nullable: false });
            engine::declare_public_readonly(class, &CLAIMS, PropertyType::Mask(MAY_BE_ARRAY));
            engine::declare_public_readonly(class, &ERROR, PropertyType::Class { name: "Throwable", nullable: true });
            PARENT.store(class, Ordering::Release);
        })
        .register()?;
    leaf::class(PROOF, PROOF_METHODS)
        .extends((parent, BASE))
        .flags(flags | ClassFlags::Final)
        .registration(|class, tables| {
            leaf::patch(class, PROOF_METHODS, tables, &["status", "claims", "error"]);
            types(class, 5);
            engine::declare_public_readonly(class, &DIFFICULTY, PropertyType::Mask(MAY_BE_LONG));
            engine::declare_public_readonly(class, &ELAPSED, PropertyType::Mask(MAY_BE_LONG));
            CHILD.store(class, Ordering::Release);
        })
        .register()
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    initialize(ex, false);
}
fn proof(ex: &mut ExecuteData, _: &mut Zval) {
    initialize(ex, true);
}

fn integer(ex: &mut ExecuteData, index: usize) -> Option<Zval> {
    let mut value = Zval::new();
    value.set_long(match engine::arg(ex, index) {
        Some(arg) => engine::long_arg(ex, u32::try_from(index + 1).ok()?, arg)?,
        None => 0,
    });
    Some(value)
}

fn initialize(ex: &mut ExecuteData, proof: bool) -> Option<()> {
    let (name, last) = if proof { (PROOF, 5) } else { (BASE, 3) };
    let Some(status) = engine::arg(ex, 0) else {
        engine::too_few(ex, &format!("{name}::__construct"), 0, 1, last);
        return None;
    };
    let status = status.dereference();
    if !status.object().is_some_and(|o| o.get_class_entry().name() == Some(STATUS)) {
        engine::type_error(ex, 1, STATUS, status);
        return None;
    }
    let status = status.shallow_clone();
    let claims = match engine::arg(ex, 1) {
        Some(arg) => engine::array_arg(ex, 2, arg.dereference())?,
        None => engine::empty_array(),
    };
    let metrics = if proof { Some((integer(ex, 2)?, integer(ex, 3)?)) } else { None };
    let mut error = Zval::new();
    if let Some(arg) = engine::arg(ex, last - 1) {
        let arg = arg.dereference();
        if !arg.is_null() && !arg.object().is_some_and(|o| o.instance_of(ce::throwable())) {
            engine::type_error(ex, u32::try_from(last).ok()?, "?Throwable", arg);
            return None;
        }
        error = arg.shallow_clone();
    }
    let this = leaf::this(ex)?;
    // Only the final proof class is known to inherit all three slots unchanged.
    let scope = if let Some((difficulty, elapsed)) = metrics {
        let child = leaf::stored(&CHILD);
        engine::initialize(child, this, &DIFFICULTY, difficulty);
        if engine::has_exception() {
            return None;
        }
        engine::initialize(child, this, &ELAPSED, elapsed);
        if engine::has_exception() {
            return None;
        }
        child
    } else {
        parent()
    };
    engine::initialize(scope, this, &STATE, status);
    if engine::has_exception() {
        return None;
    }
    engine::initialize(scope, this, &CLAIMS, claims);
    if !engine::has_exception() {
        engine::initialize(scope, this, &ERROR, error);
    }
    Some(())
}

fn is_valid(ex: &mut ExecuteData, ret: &mut Zval) {
    let this = leaf::this(ex).expect("challenge result");
    let child = leaf::stored(&CHILD);
    let scope = if std::ptr::eq(this.get_class_entry(), child) { child } else { parent() };
    let Some(state) = engine::get(scope, this, &STATE) else { return };
    let object = state.object().expect("challenge status");
    let props = object.get_properties().expect("enum properties");
    let value = props.get("value").expect("backed enum");
    ret.set_bool(value.indirect().unwrap_or(value).str() == Some(Status::Valid.as_str()));
}
