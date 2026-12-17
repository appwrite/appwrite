//! `Utopia\Query` over [`utopia_query`], one part of the package at a time. What is here
//! so far: the statement classifiers, the tokenizers, `Query` (in `value`), the AST's parser
//! and serializers, the schemas, the builders and the optional query types.

pub mod ast;
pub mod builder;
pub mod classifier;
mod enums;
mod exceptions;
pub mod features;
mod format;
mod interfaces;
mod records;
pub mod schema;
pub mod tokenizer;
pub mod value;

use ext_php_rs::convert::{FromZval, IntoZval, StubLiteral};
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ce};
use utopia_query::StringLiteral;

use crate::emails::{construct, string};
use crate::libraries::Library;

/// Register the optional query types together. Token's constructor takes a TokenType.
pub const TYPES: Library = Library {
    name: "query-types",
    switchable: true,
    needs: &["query"],
    startup: || {
        exceptions::register()?;
        enums::register()?;
        records::register()?;
        interfaces::register()
    },
    ..Library::NONE
};

/// `query`: the classes of `Utopia\Query` the extension serves. The feature interfaces are built
/// by hand; the rest are `#[php_class]` classes.
pub const LIBRARY: Library = Library {
    name: "query",
    classes: |module| {
        module
            .enumeration::<classifier::Type>()
            .interface::<classifier::PhpInterfaceClassifier>()
            .class::<classifier::Sql>()
            .class::<classifier::MySqlClassifier>()
            .class::<classifier::PostgreSqlClassifier>()
            .class::<classifier::MongoDbClassifier>()
            .class::<value::Query>()
            .class::<tokenizer::Tokenizer>()
            .class::<tokenizer::MySql>()
            .class::<tokenizer::MariaDb>()
            .class::<tokenizer::PostgreSql>()
            .class::<tokenizer::Sqlite>()
            .class::<tokenizer::ClickHouse>()
            .class::<ast::Grammar>()
            .class::<ast::Parser>()
            .class::<ast::Serializer>()
            .class::<ast::MySqlSerializer>()
            .class::<ast::MariaDbSerializer>()
            .class::<ast::PostgreSqlSerializer>()
            .class::<ast::SqliteSerializer>()
            .class::<ast::ClickHouseSerializer>()
            .interface::<schema::feature::PhpInterfaceAnalyzeTable>()
            .interface::<schema::feature::PhpInterfaceColumnComments>()
            .interface::<schema::feature::PhpInterfaceCreatePartition>()
            .interface::<schema::feature::PhpInterfaceDatabases>()
            .interface::<schema::feature::PhpInterfaceDropPartition>()
            .interface::<schema::feature::PhpInterfaceForeignKeys>()
            .interface::<schema::feature::PhpInterfaceMaterializedViews>()
            .interface::<schema::feature::PhpInterfacePartitioning>()
            .interface::<schema::feature::PhpInterfaceProcedures>()
            .interface::<schema::feature::PhpInterfaceRenameIndex>()
            .interface::<schema::feature::PhpInterfaceReplaceView>()
            .interface::<schema::feature::PhpInterfaceSequences>()
            .interface::<schema::feature::PhpInterfaceTableComments>()
            .interface::<schema::feature::PhpInterfaceTriggers>()
            .interface::<schema::feature::PhpInterfaceTypes>()
            .interface::<schema::feature::PhpInterfaceViews>()
            .class::<schema::Base>()
            .class::<schema::Sql>()
            .class::<schema::MySqlSchema>()
            .class::<schema::PostgreSqlSchema>()
            .class::<schema::SqliteSchema>()
            .class::<schema::ClickHouseSchema>()
            .class::<schema::MongoDbSchema>()
            .interface::<builder::PhpInterfaceCompiler>()
            .class::<builder::Base>()
            .class::<builder::Sql>()
            .class::<builder::MySqlBuilder>()
            .class::<builder::MariaDbBuilder>()
            .class::<builder::PostgreSqlBuilder>()
            .class::<builder::SqliteBuilder>()
            .class::<builder::ClickHouseBuilder>()
            .class::<builder::MongoDbBuilder>()
    },
    startup: features::register,
    retarget: || {
        value::retarget();
        classifier::retarget();
    },
    request_shutdown: || {
        value::request_shutdown();
        classifier::request_shutdown();
        ast::request_shutdown();
        schema::request_shutdown();
        builder::request_shutdown();
    },
    ..Library::NONE
};

/// `error` as the exception the PHP package throws for it, its message byte for byte.
/// Lookup works with both the PHP fallback and the optional native query types.
pub fn exception(error: &utopia_query::Error) -> PhpException {
    let class = ClassEntry::try_find(error.php_class()).unwrap_or_else(ce::exception);
    match construct(class, &mut [string(&error.message_bytes())])
        .and_then(|object| object.into_zval(false).map_err(PhpException::from))
    {
        Ok(object) => PhpException::new(error.to_string(), 0, class).with_object(object),
        Err(failed) => failed,
    }
}

/// A `Utopia\Query\StringLiteral` argument: on either implementation a case
/// object keeps its name in its first slot.
pub struct Rules(pub StringLiteral);

impl<'a> FromZval<'a> for Rules {
    const TYPE: DataType = DataType::object("Utopia\\Query\\StringLiteral");

    fn from_zval(zval: &'a Zval) -> Option<Self> {
        let object = zval.object().filter(|object| {
            ClassEntry::try_find("Utopia\\Query\\StringLiteral").is_some_and(|class| object.instance_of(class))
        })?;
        let name = ast::slots(object).first()?.str()?;
        StringLiteral::CASES.iter().find(|(_, case)| *case == name).map(|(rules, _)| Rules(*rules))
    }
}

impl StubLiteral for Rules {
    fn stub_literal(&self) -> String {
        let name = StringLiteral::CASES.iter().find(|(rules, _)| *rules == self.0).map_or("Backslash", |found| found.1);
        format!("\\Utopia\\Query\\StringLiteral::{name}")
    }
}
