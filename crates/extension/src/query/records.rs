//! Readonly query classes whose constructors only promote required arguments.
//! Keep normal Zend objects so the builder, parser, and PHP all see the same slots.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData};

use crate::classes::engine::{self, MAY_BE_LONG, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf;
use crate::panic::guarded;

const KIND: &str = "Utopia\\Query\\Tokenizer\\TokenType";

fn argument(ex: &mut ExecuteData, index: usize, mask: u32) -> Option<Zval> {
    let arg = engine::arg(ex, index).expect("arity checked");
    let number = u32::try_from(index + 1).expect("parameter number");
    match mask {
        MAY_BE_STRING => engine::str_zval_arg(ex, number, arg),
        MAY_BE_LONG => {
            let mut value = Zval::new();
            value.set_long(engine::long_arg(ex, number, arg)?);
            Some(value)
        }
        // TokenType is an enum, so there are no subclasses.
        leaf::CLASS if arg.object().is_some_and(|o| o.get_class_entry().name() == Some(KIND)) => {
            Some(arg.shallow_clone())
        }
        leaf::CLASS => {
            engine::type_error(ex, number, KIND, arg);
            None
        }
        _ => unreachable!("unsupported property type"),
    }
}

// Each expansion owns the class pointer and property offsets for one class.
// Convert every argument before the first assignment, just as PHP does.
macro_rules! record {
    ($name:literal, $($field:literal => $mask:expr),+ $(,)?) => {{
        static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
        const PARAMS: &[leaf::Param] = &[$(($field, $mask, None)),+];
        static PROPERTIES: [Property; PARAMS.len()] = [$(Property::new($field)),+];
        const METHODS: &[leaf::Method] = &[leaf::Method {
            name: "__construct",
            handler: guarded!(construct),
            flags: leaf::PUBLIC,
            params: PARAMS,
            returns: 0,
        }];

        fn construct(ex: &mut ExecuteData, _: &mut Zval) {
            let count = engine::args_count(ex);
            if count < PARAMS.len() {
                engine::too_few(ex, concat!($name, "::__construct"), count, PARAMS.len(), PARAMS.len());
                return;
            }
            let mut values = std::array::from_fn::<_, { PARAMS.len() }, _>(|_| Zval::new());
            for (index, (_, mask, _)) in PARAMS.iter().enumerate() {
                let Some(value) = argument(ex, index, *mask) else { return };
                values[index] = value;
            }
            let this = leaf::this(ex).expect("record instance");
            let scope = leaf::stored(&CLASS);
            for (property, value) in PROPERTIES.iter().zip(values) {
                engine::initialize(scope, this, property, value);
                if engine::has_exception() {
                    return;
                }
            }
        }

        leaf::class($name, METHODS)
            .flags(ClassFlags::ReadonlyClass | ClassFlags::NoDynamicProperties)
            .registration(|class, tables| {
                leaf::patch(class, METHODS, tables, &[]);
                let info = engine::arg_info(class, "__construct").expect("record constructor");
                for (index, (_, mask, _)) in PARAMS.iter().enumerate() {
                    let ty = if *mask == leaf::CLASS {
                        engine::set_class_type(&mut info[index + 1], KIND);
                        PropertyType::Class { name: KIND, nullable: false }
                    } else {
                        PropertyType::Mask(*mask)
                    };
                    engine::declare_public_readonly(class, &PROPERTIES[index], ty);
                }
                CLASS.store(class, Ordering::Release);
            })
            .register()?;
    }};
}

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    record!("Utopia\\Query\\Tokenizer\\Token", "type" => leaf::CLASS, "value" => MAY_BE_STRING, "position" => MAY_BE_LONG);
    record!("Utopia\\Query\\Schema\\RenameColumn", "from" => MAY_BE_STRING, "to" => MAY_BE_STRING);
    record!("Utopia\\Query\\Builder\\JoinOn", "left" => MAY_BE_STRING, "operator" => MAY_BE_STRING, "right" => MAY_BE_STRING);
    record!("Utopia\\Query\\Builder\\ColumnPredicate", "left" => MAY_BE_STRING, "operator" => MAY_BE_STRING, "right" => MAY_BE_STRING);
    Ok(())
}
