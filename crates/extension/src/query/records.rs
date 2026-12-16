//! Readonly query classes with promoted constructor arguments. Ordinary
//! Zend objects let the builder, parser, and PHP share the same property slots.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::args::ArgInfoTables;
use ext_php_rs::builders::ClassBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_query::ast::Grammar;

use crate::classes::engine::{
    self, MAY_BE_ANY, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_DOUBLE, MAY_BE_LONG, MAY_BE_NULL, MAY_BE_STRING, Property,
    PropertyType,
};
use crate::classes::leaf;
use crate::panic::guarded;

const EXPRESSION: &str = r"Utopia\Query\AST\Expression";
static INTERFACE: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());

fn expression() -> &'static ClassEntry {
    leaf::stored(&INTERFACE)
}

#[derive(Clone, Copy)]
struct Validation {
    accepts: fn(&str) -> bool,
    prefix: &'static [u8],
}

#[derive(Clone, Copy)]
struct Field {
    mask: u32,
    name: &'static str,
    default: Option<&'static str>,
    validation: Option<Validation>,
}

const fn scalar(mask: u32, name: &'static str) -> Field {
    Field { mask, name, default: None, validation: None }
}

const fn object(name: &'static str) -> Field {
    scalar(leaf::CLASS, name)
}

const TEXT: Field = scalar(MAY_BE_STRING, "string");
const INT: Field = scalar(MAY_BE_LONG, "int");
const BOOL: Field = scalar(MAY_BE_BOOL, "bool");
const ARRAY: Field = scalar(MAY_BE_ARRAY, "array");
const MIXED: Field = scalar(MAY_BE_ANY, "mixed");
const LITERAL: Field =
    scalar(MAY_BE_STRING | MAY_BE_LONG | MAY_BE_DOUBLE | MAY_BE_BOOL | MAY_BE_NULL, "string|int|float|bool|null");
const EXPR: Field = object(EXPRESSION);
const SELECT: Field = object(r"Utopia\Query\AST\Statement\Select");
const BUILDER: Field = object(r"Utopia\Query\Builder");

impl Field {
    const fn validate(self, accepts: fn(&str) -> bool, prefix: &'static [u8]) -> Self {
        Self { validation: Some(Validation { accepts, prefix }), ..self }
    }

    const fn nullable(self) -> Self {
        Self { mask: self.mask | MAY_BE_NULL, ..self }
    }

    const fn default(self, value: &'static str) -> Self {
        Self { default: Some(value), ..self }
    }

    const fn param(self, name: &'static str) -> leaf::Param {
        let mask = if self.mask & leaf::CLASS != 0 { leaf::CLASS } else { self.mask };
        (name, mask, self.default)
    }

    fn argument(self, ex: &mut ExecuteData, index: usize) -> Option<Zval> {
        let Some(arg) = engine::arg(ex, index) else {
            let mut value = Zval::new();
            match self.default.expect("required arguments checked") {
                "null" => {}
                "[]" => return Some(engine::empty_array()),
                "''" => return Some(crate::emails::string(b"")),
                "true" => value.set_bool(true),
                "false" => value.set_bool(false),
                _ => unreachable!("unsupported default"),
            }
            return Some(value);
        };
        let number = u32::try_from(index + 1).expect("parameter number");
        let value = arg.dereference();
        if self.mask == MAY_BE_ANY || (value.is_null() && self.mask & MAY_BE_NULL != 0) {
            return Some(value.shallow_clone());
        }
        if self.mask & leaf::CLASS != 0 {
            if value.object().is_some_and(|o| {
                o.get_class_entry().name() == Some(self.name)
                    || ClassEntry::try_find(self.name).is_some_and(|class| o.instance_of(class))
            }) {
                return Some(value.shallow_clone());
            }
        } else if self.mask & MAY_BE_ARRAY != 0 {
            if value.is_array() {
                return Some(value.shallow_clone());
            }
        } else if self.mask == MAY_BE_STRING {
            return engine::str_zval_arg(ex, number, arg);
        } else {
            return engine::scalar_arg(ex, number, value, self.mask, &self.expected());
        }
        engine::type_error(ex, number, &self.expected(), value);
        None
    }

    fn expected(self) -> std::borrow::Cow<'static, str> {
        if self.mask & MAY_BE_NULL != 0 && self.mask != LITERAL.mask {
            format!("?{}", self.name).into()
        } else {
            self.name.into()
        }
    }
}

fn declare(
    class: &mut ClassEntry,
    methods: &[leaf::Method],
    tables: ArgInfoTables,
    fields: &[Field],
    properties: &[Property],
) {
    leaf::patch(class, methods, tables, &[]);
    let info = engine::arg_info(class, "__construct").expect("record constructor");
    for (index, field) in fields.iter().enumerate() {
        let ty = if field.mask & leaf::CLASS != 0 {
            engine::set_class_type(&mut info[index + 1], field.name);
            info[index + 1].type_.type_mask |= field.mask & MAY_BE_NULL;
            PropertyType::Class { name: field.name, nullable: field.mask & MAY_BE_NULL != 0 }
        } else {
            PropertyType::Mask(field.mask)
        };
        engine::declare_public_readonly(class, &properties[index], ty);
    }
}

// Convert every argument before the first assignment, just as PHP does.
fn initialize<const N: usize>(
    ex: &mut ExecuteData,
    name: &str,
    scope: &ClassEntry,
    fields: &[Field; N],
    properties: &[Property; N],
) {
    let count = engine::args_count(ex);
    if count < N && fields[count].default.is_none() {
        let required = fields.iter().take_while(|field| field.default.is_none()).count();
        engine::too_few(ex, name, count, required, N);
        return;
    }
    let mut values = [const { Zval::new() }; N];
    for (index, field) in fields.iter().enumerate() {
        let Some(value) = field.argument(ex, index) else { return };
        values[index] = value;
    }
    // PHP assigns promoted properties before throwing from the constructor body.
    // Keep the original argument bytes for messages, including NUL and non-UTF-8.
    let invalid = fields.iter().zip(&values).find_map(|(field, value)| {
        let rule = field.validation?;
        let bytes = value.zend_str().expect("validated string").as_bytes();
        (!(rule.accepts)(&super::ast::wide(bytes))).then(|| [rule.prefix, bytes].concat())
    });
    let this = leaf::this(ex).expect("record instance");
    for (property, value) in properties.iter().zip(values) {
        engine::initialize(scope, this, property, value);
        if engine::has_exception() {
            return;
        }
    }
    if let Some(message) = invalid {
        crate::emails::throwable(super::exceptions::validation(), &message).throw();
    }
}

#[derive(PartialEq)]
enum Kind {
    Plain,
    Expression,
    Final,
}

// Each class owns a pointer and a table of offsets. Its constructor signature
// and promoted properties come from the same field list.
macro_rules! record {
    ($name:literal, $kind:ident, $($field:literal => $ty:expr),+ $(,)?) => {{
        static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
        const PARAMS: &[leaf::Param] = &[$(($ty).param($field)),+];
        const FIELDS: [Field; PARAMS.len()] = [$($ty),+];
        static PROPERTIES: [Property; PARAMS.len()] = [$(Property::new($field)),+];
        const METHODS: &[leaf::Method] = &[leaf::Method {
            name: "__construct",
            handler: guarded!(construct),
            flags: leaf::PUBLIC,
            params: PARAMS,
            returns: 0,
        }];
        fn construct(ex: &mut ExecuteData, _: &mut Zval) {
            initialize(ex, concat!($name, "::__construct"), leaf::stored(&CLASS), &FIELDS, &PROPERTIES);
        }
        let mut flags = ClassFlags::ReadonlyClass | ClassFlags::NoDynamicProperties;
        let mut builder = leaf::class($name, METHODS);
        if Kind::$kind == Kind::Final {
            flags |= ClassFlags::Final;
        }
        if Kind::$kind == Kind::Expression {
            builder = builder.implements((expression, EXPRESSION));
        }
        builder.flags(flags).registration(|class, tables| {
            declare(class, METHODS, tables, &FIELDS, &PROPERTIES);
            CLASS.store(class, Ordering::Release);
        }).register()?;
    }};
}

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    ClassBuilder::new(EXPRESSION)
        .flags(ClassFlags::Interface)
        .registration(|class, tables| {
            INTERFACE.store(class, Ordering::Release);
            Box::leak(tables);
        })
        .register()?;
    record!(r"Utopia\Query\AST\Call\Func", Expression,
        "name" => TEXT.validate(Grammar::is_identifier, b"Invalid function name: "),
        "arguments" => ARRAY.default("[]"),
        "distinct" => BOOL.default("false"),
        "filter" => EXPR.nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\Expression\Cast", Expression,
        "expression" => EXPR,
        "type" => TEXT.validate(Grammar::is_type, b"Invalid cast type: "),
    );
    record!(r"Utopia\Query\Schema\CheckConstraint", Final,
        "name" => TEXT.validate(Grammar::is_identifier, b"Invalid check constraint name: "),
        "expression" => TEXT,
    );
    record!(r"Utopia\Query\AST\Definition\Cte", Plain,
        "name" => TEXT,
        "query" => SELECT,
        "columns" => ARRAY.default("[]"),
        "recursive" => BOOL.default("false"),
    );
    record!(r"Utopia\Query\AST\Definition\Window", Plain,
        "name" => TEXT,
        "specification" => object(r"Utopia\Query\AST\Specification\Window"),
    );
    record!(r"Utopia\Query\AST\Expression\Aliased", Expression,
        "expression" => EXPR,
        "alias" => TEXT,
    );
    record!(r"Utopia\Query\AST\Expression\Between", Expression,
        "expression" => EXPR,
        "low" => EXPR,
        "high" => EXPR,
        "negated" => BOOL.default("false"),
    );
    record!(r"Utopia\Query\AST\Expression\Binary", Expression,
        "left" => EXPR,
        "operator" => TEXT,
        "right" => EXPR,
        "escape" => EXPR.nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\Expression\CaseWhen", Expression,
        "condition" => EXPR,
        "result" => EXPR,
    );
    record!(r"Utopia\Query\AST\Expression\Conditional", Expression,
        "operand" => EXPR.nullable(),
        "whens" => ARRAY,
        "else" => EXPR.nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\Expression\Exists", Expression,
        "subquery" => SELECT,
        "negated" => BOOL.default("false"),
    );
    record!(r"Utopia\Query\AST\Expression\Subquery", Expression,
        "query" => SELECT,
    );
    record!(r"Utopia\Query\AST\Expression\Unary", Expression,
        "operator" => TEXT,
        "operand" => EXPR,
        "prefix" => BOOL.default("true"),
    );
    record!(r"Utopia\Query\AST\Expression\Window", Expression,
        "function" => EXPR,
        "windowName" => TEXT.nullable().default("null"),
        "specification" => object(r"Utopia\Query\AST\Specification\Window").nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\Literal", Expression,
        "value" => LITERAL,
    );
    record!(r"Utopia\Query\AST\Placeholder", Expression,
        "value" => TEXT,
    );
    record!(r"Utopia\Query\AST\Raw", Expression,
        "sql" => TEXT,
    );
    record!(r"Utopia\Query\AST\Reference\Column", Expression,
        "name" => TEXT,
        "table" => TEXT.nullable().default("null"),
        "schema" => TEXT.nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\Reference\Table", Plain,
        "name" => TEXT,
        "alias" => TEXT.nullable().default("null"),
        "schema" => TEXT.nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\Specification\Window", Plain,
        "partitionBy" => ARRAY.default("[]"),
        "orderBy" => ARRAY.default("[]"),
        "frameType" => TEXT.nullable().default("null"),
        "frameStart" => TEXT.nullable().default("null"),
        "frameEnd" => TEXT.nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\Star", Expression,
        "table" => TEXT.nullable().default("null"),
        "schema" => TEXT.nullable().default("null"),
    );
    record!(r"Utopia\Query\AST\SubquerySource", Plain,
        "query" => SELECT,
        "alias" => TEXT,
    );
    record!(r"Utopia\Query\Builder\Binding", Plain,
        "value" => MIXED,
        "column" => TEXT.nullable().default("null"),
    );
    record!(r"Utopia\Query\Builder\Case\WhenClause", Plain,
        "kind" => object(r"Utopia\Query\Builder\Case\Kind"),
        "column" => TEXT.nullable(),
        "operator" => object(r"Utopia\Query\Builder\Case\Operator").nullable(),
        "value" => MIXED,
        "then" => MIXED,
        "values" => ARRAY.default("[]"),
        "rawCondition" => TEXT.nullable().default("null"),
        "rawBindings" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\ColumnPredicate", Plain,
        "left" => TEXT,
        "operator" => TEXT,
        "right" => TEXT,
    );
    record!(r"Utopia\Query\Builder\Condition", Plain,
        "expression" => TEXT,
        "bindings" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\CteClause", Plain,
        "name" => TEXT,
        "query" => TEXT,
        "bindings" => ARRAY,
        "recursive" => BOOL,
        "columns" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\ExistsSubquery", Plain,
        "subquery" => BUILDER,
        "not" => BOOL,
    );
    record!(r"Utopia\Query\Builder\JoinOn", Plain,
        "left" => TEXT,
        "operator" => TEXT,
        "right" => TEXT,
    );
    record!(r"Utopia\Query\Builder\LateralJoin", Plain,
        "subquery" => BUILDER,
        "alias" => TEXT,
        "type" => object(r"Utopia\Query\Builder\JoinType"),
    );
    record!(r"Utopia\Query\Builder\MergeClause", Plain,
        "action" => TEXT,
        "matched" => BOOL,
        "bindings" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\MongoDB\UpdateOperation", Final,
        "operator" => object(r"Utopia\Query\Builder\MongoDB\UpdateOperator"),
        "fields" => ARRAY,
    );
    record!(r"Utopia\Query\Builder\ParsedQuery", Plain,
        "filters" => ARRAY.default("[]"),
        "selections" => ARRAY.default("[]"),
        "aggregations" => ARRAY.default("[]"),
        "groupBy" => ARRAY.default("[]"),
        "having" => ARRAY.default("[]"),
        "distinct" => BOOL.default("false"),
        "joins" => ARRAY.default("[]"),
        "unions" => ARRAY.default("[]"),
        "limit" => INT.nullable().default("null"),
        "offset" => INT.nullable().default("null"),
        "cursor" => MIXED.default("null"),
        "cursorDirection" => object(r"Utopia\Query\CursorDirection").nullable().default("null"),
        "timeBuckets" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\PostgreSQL\DeleteUsing", Plain,
        "table" => TEXT,
        "condition" => TEXT.default("''"),
        "bindings" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\PostgreSQL\MergeTarget", Plain,
        "target" => TEXT,
        "source" => BUILDER.nullable().default("null"),
        "alias" => TEXT.default("''"),
        "condition" => TEXT.default("''"),
        "bindings" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\PostgreSQL\UpdateFrom", Plain,
        "table" => TEXT,
        "alias" => TEXT.default("''"),
        "condition" => TEXT.default("''"),
        "bindings" => ARRAY.default("[]"),
    );
    record!(r"Utopia\Query\Builder\SubSelect", Plain,
        "subquery" => BUILDER,
        "alias" => TEXT,
    );
    record!(r"Utopia\Query\Builder\UnionClause", Plain,
        "type" => object(r"Utopia\Query\Builder\UnionType"),
        "query" => TEXT,
        "bindings" => ARRAY,
    );
    record!(r"Utopia\Query\Builder\WhereInSubquery", Plain,
        "column" => TEXT,
        "subquery" => BUILDER,
        "not" => BOOL,
    );
    record!(r"Utopia\Query\Builder\WindowDefinition", Plain,
        "name" => TEXT,
        "partitionBy" => ARRAY.nullable(),
        "orderBy" => ARRAY.nullable(),
        "frame" => object(r"Utopia\Query\Builder\WindowFrame").nullable().default("null"),
    );
    record!(r"Utopia\Query\Builder\WindowSelect", Plain,
        "function" => TEXT,
        "alias" => TEXT,
        "partitionBy" => ARRAY.nullable(),
        "orderBy" => ARRAY.nullable(),
        "windowName" => TEXT.nullable().default("null"),
        "frame" => object(r"Utopia\Query\Builder\WindowFrame").nullable().default("null"),
    );
    record!(r"Utopia\Query\Schema\RenameColumn", Plain,
        "from" => TEXT,
        "to" => TEXT,
    );
    record!(r"Utopia\Query\Tokenizer\Token", Plain,
        "type" => object(r"Utopia\Query\Tokenizer\TokenType"),
        "value" => TEXT,
        "position" => INT,
    );
    Ok(())
}
