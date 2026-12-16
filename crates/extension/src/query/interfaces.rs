//! PHP code can implement the query hooks and AST visitor in either mode.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::zend::ClassEntry;

use crate::classes::leaf;

const HOOK: &str = r"Utopia\Query\Hook";
static BASE: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());

fn hook(name: &'static str) -> ClassBuilder {
    ClassBuilder::new(name).flags(ClassFlags::Interface).implements((|| leaf::stored(&BASE), HOOK))
}

fn register_interface(builder: ClassBuilder) -> ext_php_rs::error::Result<()> {
    builder
        .registration(|_, tables| {
            Box::leak(tables);
        })
        .register()
}

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    use DataType::{Array, Mixed, String, Void};
    let flags = MethodFlags::Public | MethodFlags::Abstract;
    ClassBuilder::new(HOOK)
        .flags(ClassFlags::Interface)
        .registration(|class, tables| {
            BASE.store(class, Ordering::Release);
            Box::leak(tables);
        })
        .register()?;

    register_interface(hook(r"Utopia\Query\Hook\Attribute").method(
        FunctionBuilder::new_abstract("resolve").arg(Arg::new("attribute", String)).returns(String, false, false),
        flags,
    ))?;
    register_interface(hook(r"Utopia\Query\Hook\Filter").method(
        FunctionBuilder::new_abstract("filter").arg(Arg::new("table", String)).returns(
            DataType::object(r"Utopia\Query\Builder\Condition"),
            false,
            false,
        ),
        flags,
    ))?;
    register_interface(
        hook(r"Utopia\Query\Hook\Join\Filter").method(
            FunctionBuilder::new_abstract("filterJoin")
                .arg(Arg::new("table", String))
                .arg(Arg::new("joinType", DataType::object(r"Utopia\Query\Builder\JoinType")))
                .returns(DataType::object(r"Utopia\Query\Hook\Join\Condition"), false, true),
            flags,
        ),
    )?;

    let mut write = hook(r"Utopia\Query\Hook\Write").method(
        FunctionBuilder::new_abstract("decorateRow")
            .arg(Arg::new("row", Array))
            .not_required()
            .arg(Arg::new("metadata", Array).default("[]"))
            .returns(Array, false, false),
        flags,
    );
    for name in ["afterCreate", "afterUpdate", "afterBatchUpdate", "afterDelete"] {
        let mut method = FunctionBuilder::new_abstract(name).arg(Arg::new("table", String));
        if name == "afterBatchUpdate" {
            method = method.arg(Arg::new("updateData", Array));
        }
        let parameter = if name == "afterDelete" { "ids" } else { "metadata" };
        write = write.method(
            method.arg(Arg::new(parameter, Array)).arg(Arg::new("context", Mixed)).returns(Void, false, false),
            flags,
        );
    }
    register_interface(write)?;

    let mut visitor = ClassBuilder::new(r"Utopia\Query\AST\Visitor").flags(ClassFlags::Interface);
    for (name, param, class) in [
        ("visitExpression", "expression", r"Utopia\Query\AST\Expression"),
        ("visitTableReference", "reference", r"Utopia\Query\AST\Reference\Table"),
        ("visitSelect", "stmt", r"Utopia\Query\AST\Statement\Select"),
    ] {
        visitor = visitor.method(
            FunctionBuilder::new_abstract(name).arg(Arg::new(param, DataType::object(class))).returns(
                DataType::object(class),
                false,
                false,
            ),
            flags,
        );
    }
    register_interface(visitor)
}
