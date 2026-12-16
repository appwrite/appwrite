//! Register the query enums from the crate in declaration order. Methods use the crate directly. Zend supplies cases(), from() and tryFrom().
use std::cell::Cell;

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{EnumBuilder, FunctionBuilder};
use ext_php_rs::enum_::{Discriminant, EnumCase};
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use utopia_query::{
    CursorDirection, Method, NullsPosition, OrderDirection, StringLiteral, builder, hook::Placement, schema,
    tokenizer::TokenType,
};

use crate::classes::{engine, leaf};
use crate::libraries::Library;
use crate::panic::guarded;

pub const LIBRARY: Library = Library {
    name: "query-types",
    switchable: true,
    needs: &["query"],
    startup: register,
    request_shutdown: || VALIDATION.set(None),
    ..Library::NONE
};

thread_local! {
    // This class belongs to the PHP package. Its entry lives for one request.
    static VALIDATION: Cell<Option<&'static ClassEntry>> = const { Cell::new(None) };
}

// EnumBuilder needs case descriptors that live for the process. Build them
// once at module startup, from the same tables the crate uses for lookups.
fn enumeration(
    name: &'static str,
    cases: impl IntoIterator<Item = (&'static str, Option<&'static str>)>,
) -> EnumBuilder {
    let mut builder = EnumBuilder::new(name);
    for (name, value) in cases {
        let case = EnumCase { name, discriminant: value.map(Discriminant::String), docs: &[] };
        builder = builder.case(Box::leak(Box::new(case)));
    }
    builder.registration(|_, tables| {
        // Zend retains pointers to these argument tables for the process.
        Box::leak(tables);
    })
}

pub(super) fn case_name(ex: &mut ExecuteData) -> &str {
    super::ast::slots(ex.get_self().expect("enum instance"))[0].str().expect("case name")
}

// Each method is called only on a case registered from that same enum.
fn method(ex: &mut ExecuteData) -> Method {
    Method::from_name(case_name(ex)).expect("registered Method case")
}

fn string_method(name: &'static str, handler: leaf::FunctionHandler) -> FunctionBuilder<'static> {
    FunctionBuilder::new(name, handler).returns(DataType::String, false, false)
}

fn predicate(name: &'static str, handler: leaf::FunctionHandler) -> FunctionBuilder<'static> {
    FunctionBuilder::new(name, handler).returns(DataType::Bool, false, false)
}

fn sql_function(ex: &mut ExecuteData, retval: &mut Zval) {
    match method(ex).sql_function() {
        Some(name) => leaf::set_str(retval, name.as_bytes()),
        None => retval.set_null(),
    }
}

fn register() -> ext_php_rs::error::Result<()> {
    macro_rules! cases {
        ($kind:ty) => {
            enumeration(<$kind>::PHP_CLASS, <$kind>::CASES.iter().map(|case| (case.name(), Some(case.as_str()))))
        };
    }
    macro_rules! backed {
        ($($kind:ty),+ $(,)?) => {
            $(
                cases!($kind).register()?;
            )+
        };
    }
    backed!(
        CursorDirection,
        NullsPosition,
        OrderDirection,
        builder::Kind,
        builder::JoinType,
        builder::UnionType,
        builder::AsofOperator,
        builder::Operation,
        builder::PipelineStage,
        builder::UpdateOperator,
        schema::ColumnType,
        schema::IndexAlgorithm,
        schema::IndexType,
        schema::Order,
        schema::ParameterDirection,
        schema::PartitionType,
        schema::TriggerEvent,
        schema::TriggerTiming,
    );
    macro_rules! method_predicate {
        ($name:literal, $test:ident) => {{
            fn run(ex: &mut ExecuteData, retval: &mut Zval) {
                leaf::set_bool(retval, method(ex).$test());
            }
            predicate($name, guarded!(run))
        }};
    }
    cases!(builder::Format)
        .method(super::format::serialize_method(), leaf::PUBLIC)
        .registration(|class, tables| {
            super::format::declare_rows(class);
            Box::leak(tables);
        })
        .register()?;
    cases!(Method)
        .method(method_predicate!("isFilter", is_filter), leaf::PUBLIC)
        .method(method_predicate!("isSpatial", is_spatial), leaf::PUBLIC)
        .method(method_predicate!("isVector", is_vector), leaf::PUBLIC)
        .method(method_predicate!("isJson", is_json), leaf::PUBLIC)
        .method(method_predicate!("isNested", is_nested), leaf::PUBLIC)
        .method(method_predicate!("isAggregate", is_aggregate), leaf::PUBLIC)
        .method(method_predicate!("isJoinCondition", is_join_condition), leaf::PUBLIC)
        .method(method_predicate!("isJoin", is_join), leaf::PUBLIC)
        .method(
            FunctionBuilder::new("sqlFunction", guarded!(sql_function)).returns(DataType::String, false, true),
            leaf::PUBLIC,
        )
        .register()?;

    macro_rules! sql_enum {
        ($kind:ty, $name:literal, $operation:ident) => {{
            fn run(ex: &mut ExecuteData, retval: &mut Zval) {
                let case = <$kind>::from_name(case_name(ex)).expect("registered case");
                leaf::set_str(retval, case.$operation().as_bytes());
            }
            cases!($kind).method(string_method($name, guarded!(run)), leaf::PUBLIC).register()?;
        }};
    }
    sql_enum!(builder::Operator, "sqlOperator", sql_operator);
    sql_enum!(builder::LockMode, "toSql", to_sql);
    sql_enum!(builder::VectorMetric, "toOperator", to_operator);
    sql_enum!(schema::ForeignKeyAction, "toSql", to_sql);
    fn requires_order_by(ex: &mut ExecuteData, retval: &mut Zval) {
        let case = schema::Engine::from_name(case_name(ex)).expect("registered engine");
        leaf::set_bool(retval, case.requires_order_by());
    }
    cases!(schema::Engine)
        .method(predicate("requiresOrderBy", guarded!(requires_order_by)), leaf::PUBLIC)
        .register()?;
    enumeration("Utopia\\Query\\Tokenizer\\TokenType", TokenType::CASES.iter().map(|case| (case.name(), None)))
        .register()?;
    enumeration(
        "Utopia\\Query\\Hook\\Join\\Placement",
        [Placement::On, Placement::Where].map(|case| (case.name(), None)),
    )
    .register()?;
    super::records::register()?;
    let builder = enumeration("Utopia\\Query\\StringLiteral", StringLiteral::CASES.map(|(_, name)| (name, None)));
    let conversion = |name: &'static str, handler: leaf::FunctionHandler, parameter: &'static str| {
        FunctionBuilder::new(name, handler).arg(Arg::new(parameter, DataType::String)).required_args(1).returns(
            DataType::String,
            false,
            false,
        )
    };
    builder
        .method(conversion("quote", guarded!(quote), "value"), leaf::PUBLIC)
        .method(conversion("unquote", guarded!(unquote), "literal"), leaf::PUBLIC)
        .method(
            FunctionBuilder::new("escapePrefix", guarded!(prefix)).returns(DataType::String, false, false),
            leaf::PUBLIC,
        )
        .method(
            FunctionBuilder::new("escapesInPlainLiteral", guarded!(plain)).returns(DataType::Bool, false, false),
            leaf::PUBLIC,
        )
        .register()
}

fn rules(ex: &mut ExecuteData) -> StringLiteral {
    let name = case_name(ex);
    StringLiteral::CASES.iter().find(|(_, case)| *case == name).expect("registered case").0
}

fn prefix(ex: &mut ExecuteData, retval: &mut Zval) {
    leaf::set_str(retval, rules(ex).escape_prefix().as_bytes());
}

fn plain(ex: &mut ExecuteData, retval: &mut Zval) {
    leaf::set_bool(retval, rules(ex).escapes_in_plain_literal());
}

fn quote(ex: &mut ExecuteData, retval: &mut Zval) {
    convert(ex, retval, "Utopia\\Query\\StringLiteral::quote", StringLiteral::quote_bytes);
}

fn unquote(ex: &mut ExecuteData, retval: &mut Zval) {
    convert(ex, retval, "Utopia\\Query\\StringLiteral::unquote", StringLiteral::unquote);
}

fn convert(
    ex: &mut ExecuteData,
    retval: &mut Zval,
    method: &str,
    operation: fn(StringLiteral, &[u8]) -> utopia_query::Result<Vec<u8>>,
) {
    let Some(arg) = leaf::value_arg(ex, method) else { return };
    let Some(value) = engine::str_zval_arg(ex, 1, arg) else { return };
    match operation(rules(ex), value.zend_str().expect("string argument").as_bytes()) {
        Ok(bytes) => leaf::set_str(retval, &bytes),
        // Literal validation messages are fixed text without NUL bytes and
        // ValidationException passes its message and zero code straight to Zend.
        Err(ref error @ utopia_query::Error::Validation(ref message)) => {
            let class = VALIDATION
                .get()
                .or_else(|| {
                    let found = ClassEntry::try_find(error.php_class());
                    VALIDATION.set(found);
                    found
                })
                .unwrap_or_else(ce::exception);
            let _ = ext_php_rs::exception::throw(class, message);
        }
        Err(error) => super::exception(&error).throw(),
    }
}
