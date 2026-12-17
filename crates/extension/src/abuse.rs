//! The stores stay with PHP. A count or balance becomes the same verdict as in Rust.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::convert::IntoZval;
use ext_php_rs::exception::{PhpException, throw};
use ext_php_rs::flags::{ClassFlags, MethodFlags};
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use utopia_abuse::Verdict;

use crate::classes::engine::{self, MAY_BE_BOOL, MAY_BE_DOUBLE, MAY_BE_LONG, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf::{self, Method};
use crate::libraries::Library;
use crate::panic::guarded;

pub mod challenge_types;
pub mod identity;
pub const LIBRARY: Library = Library { name: "abuse-result", switchable: true, startup: register, ..Library::NONE };
const NAME: &str = "Utopia\\Abuse\\Result";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static FIELDS: [Property; 4] =
    [Property::new("limited"), Property::new("limit"), Property::new("remaining"), Property::new("reset")];
const FACTORY: MethodFlags = MethodFlags::Public.union(MethodFlags::Static);
const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PUBLIC,
        params: &[
            ("limited", MAY_BE_BOOL, None),
            ("limit", MAY_BE_LONG, None),
            ("remaining", MAY_BE_LONG, None),
            ("reset", MAY_BE_LONG, None),
        ],
        returns: 0,
    },
    Method {
        name: "window",
        handler: guarded!(window),
        flags: FACTORY,
        params: &[
            ("limit", MAY_BE_LONG, None),
            ("used", MAY_BE_LONG, None),
            ("window", MAY_BE_LONG, None),
            ("seconds", MAY_BE_LONG, None),
        ],
        returns: leaf::CLASS,
    },
    Method {
        name: "bucket",
        handler: guarded!(bucket),
        flags: FACTORY,
        params: &[
            ("tokens", MAY_BE_LONG, None),
            ("refillRate", MAY_BE_DOUBLE, None),
            ("available", MAY_BE_DOUBLE, None),
            ("now", MAY_BE_DOUBLE, None),
            ("consumed", MAY_BE_BOOL, None),
        ],
        returns: leaf::CLASS,
    },
];

fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .flags(ClassFlags::Final | ClassFlags::ReadonlyClass | ClassFlags::NoDynamicProperties)
        .registration(|class, tables| {
            leaf::patch(class, METHODS, tables, &[]);
            for (field, (_, mask, _)) in FIELDS.iter().zip(METHODS[0].params) {
                engine::declare_public_readonly(class, field, PropertyType::Mask(*mask));
            }
            for method in &METHODS[1..] {
                let info = engine::arg_info(class, method.name).expect("factory");
                engine::set_class_type(&mut info[0], "self");
            }
            CLASS.store(class, Ordering::Release);
        })
        .register()
}

fn arguments<const N: usize>(ex: &mut ExecuteData, class: &str, method: &Method) -> Option<[Zval; N]> {
    let count = engine::args_count(ex);
    if count < N {
        engine::too_few(ex, &format!("{class}::{}", method.name), count, N, N);
        return None;
    }
    let mut args = std::array::from_fn(|_| Zval::new());
    for (i, (out, (_, mask, _))) in args.iter_mut().zip(method.params).enumerate() {
        let arg = engine::arg(ex, i)?;
        let expected = match *mask {
            MAY_BE_BOOL => "bool",
            MAY_BE_STRING => "string",
            MAY_BE_LONG => "int",
            MAY_BE_DOUBLE => "float",
            _ => unreachable!(),
        };
        *out = engine::scalar_arg(ex, u32::try_from(i + 1).ok()?, arg, *mask, expected)?;
    }
    Some(args)
}

fn initialize(object: &mut ZendObject, values: [Zval; 4]) {
    for (field, value) in FIELDS.iter().zip(values) {
        engine::initialize(leaf::stored(&CLASS), object, field, value);
        if engine::has_exception() {
            return;
        }
    }
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let Some(values) = arguments(ex, NAME, &METHODS[0]) else { return };
    initialize(leaf::this(ex).expect("Result instance"), values);
}

fn result(ret: &mut Zval, verdict: utopia_abuse::Result<Verdict>) {
    let v = match verdict {
        Ok(v) => v,
        Err(e) => {
            let class = if matches!(e, utopia_abuse::Error::DivisionByZero(_)) {
                ce::division_by_zero_error()
            } else {
                ce::type_error()
            };
            let _ = throw(class, &e.to_string());
            return;
        }
    };
    let mut object = ZendObject::new(leaf::stored(&CLASS));
    let mut limited = Zval::new();
    limited.set_bool(v.limited);
    let [limit, remaining, reset] = [v.limit, v.remaining, v.reset].map(|n| {
        let mut z = Zval::new();
        z.set_long(n);
        z
    });
    initialize(&mut object, [limited, limit, remaining, reset]);
    if let Err(e) = object.set_zval(ret, false) {
        PhpException::from(e).throw();
    }
}

fn window(ex: &mut ExecuteData, ret: &mut Zval) {
    let count = engine::args_count(ex);
    if count < 4 {
        engine::too_few(ex, &format!("{NAME}::window"), count, 4, 4);
        return;
    }
    let mut values = [0; 4];
    for (i, value) in values.iter_mut().enumerate() {
        let Some(arg) = engine::arg(ex, i) else { return };
        let Some(n) = engine::long_arg(ex, u32::try_from(i + 1).expect("four arguments"), arg) else { return };
        *value = n;
    }
    let [limit, used, start, seconds] = values;
    result(ret, Verdict::window(limit, used, start, seconds));
}

fn bucket(ex: &mut ExecuteData, ret: &mut Zval) {
    let Some([tokens, rate, available, now, consumed]) = arguments(ex, NAME, &METHODS[2]) else { return };
    result(
        ret,
        Verdict::bucket(
            tokens.long().expect("int"),
            rate.double().expect("float"),
            available.double().expect("float"),
            now.double().expect("float"),
            consumed.bool().expect("bool"),
        ),
    );
}
