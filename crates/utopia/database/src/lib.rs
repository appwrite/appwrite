//! A document database: collections with typed attributes and indexes,
//! documents with permissions, queries, relationships, tenancy and caching,
//! over pluggable storage adapters.
//!
//! The crate reads and writes the same tables, rows and metadata as
//! `utopia-php/database`, so PHP and Rust services share one dataset.
//!
//! PHP: `utopia-php/database` 10.2.5, with the relationship indexes of 10.5.0
//! and 10.5.1 and the 10.5.1 rollback of a failed relationship update, built
//! on `utopia-php/query` ([`utopia_query`]): a database [`Query`] is a query
//! of that library, and the SQL adapters compile statements with its
//! builders.
//!
//! # Port status
//!
//! The 10.2.5 library is ported in full: the foundation (the
//! model, the adapter contract, the validators), the adapters (Memory,
//! Redis, Pool, ReadWritePool, MongoDB and the SQL ones), and the core: the [`Database`] type with its
//! caches ([`cache`]) and the hooks it implements ([`hook::Permissions`],
//! [`hook::relationships::Relationships`]), and the mirror ([`mirror::Mirror`]).
//!
//! # PHP classes and their Rust items
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Database\Document` | [`Document`], [`document::SetType`] (`SetType`), the `Document::*` constants in [`document`] |
//! | `Utopia\Database\Collection`, `Collection\Update` | [`Collection`], [`collection::Update`] |
//! | `Utopia\Database\Attribute`, `Attribute\Update` | [`Attribute`], [`attribute::Update`] |
//! | `Utopia\Database\Format`, `NumericBounds`, `IntegerWidth`, `Unchanged` | [`attribute::Format`], [`attribute::NumericBounds`], [`attribute::IntegerWidth`], [`attribute::Patch`] |
//! | `Utopia\Database\Index` | [`Index`] |
//! | `Utopia\Database\Relationship`, `Relationship\Update`, `Relationship\Page` | [`Relationship`], [`relationship::Update`], [`relationship::page::Page`] |
//! | `RelationshipType`, `RelationshipSide`, `RelationshipDeleteAction` | [`relationship::RelationshipType`], [`relationship::RelationshipSide`], [`relationship::RelationshipDeleteAction`] |
//! | `Utopia\Database\Id` | [`id`] |
//! | `Utopia\Database\Role` | [`Role`] |
//! | `Utopia\Database\Permission`, `PermissionType` | [`Permission`], [`PermissionType`] |
//! | `Utopia\Database\Capability` | [`Capability`], [`capability::Capabilities`] |
//! | `Utopia\Database\Storage` | [`storage`] |
//! | `Utopia\Database\Change` | [`Change`] |
//! | `Utopia\Database\Connection` | [`connection`] |
//! | `Utopia\Database\DateTime` | [`datetime`] |
//! | `Utopia\Database\Query`, `ParsedQuery` | [`Query`], [`query::ParsedQuery`] |
//! | `Utopia\Database\Aggregation` | [`aggregation::Aggregation`] |
//! | `Utopia\Database\Operator`, `OperatorType` | [`Operator`], [`operator::OperatorType`] |
//! | `Utopia\Database\Rounding` (internal) | [`rounding::Rounding`] |
//! | `Utopia\Database\Filter`, `Filter\{Codec, Signed, Callback, Registry}` | [`filter::Filter`], [`filter::Codec`] (`Signed` is [`filter::Codec::signature`]), [`filter::Callback`], [`filter::Registry`] |
//! | `Utopia\Database\Event`, `Event\Domain` and its subclasses, `Event\DispatcherHook` | [`Event`], [`event::Domain`], [`event::DispatcherHook`] |
//! | `Utopia\Database\Hook\*` (interfaces, `Tenancy`, `RowMetadata`) | [`hook`] |
//! | `Utopia\Database\Profiler`, `Profiler\Log` | [`Profiler`], [`profiler::Log`] |
//! | `Utopia\Database\State\{Value, Frame, Snapshot}` (`Group`: none) | [`state::Scoped`], [`state::Frame`], [`state::Snapshot`] |
//! | `Utopia\Database\Schema\{Column, Index}` | [`schema::Column`], [`schema::Index`] |
//! | `Utopia\Database\Adapter` | [`Adapter`], [`adapter::State`], [`adapter::with_transaction`] |
//! | `Adapter\{Limits, Profile, CursorBoundary, Timeout}` | [`adapter::Limits`], [`adapter::Profile`], [`adapter::CursorBoundary`], [`adapter::TimeoutState`] |
//! | `Adapter\Memory` | [`adapter::memory::Memory`] (feature `memory`, default) |
//! | `Adapter\Redis`, `Adapter\Redis\Write` | [`adapter::redis::Redis`] (feature `redis`) |
//! | `Adapter\Mongo` | [`adapter::mongo::Mongo`] (feature `mongo`) |
//! | `Adapter\Pool`, `Adapter\ReadWritePool` | [`adapter::pool::Pool`], [`adapter::pool::ReadWritePool`] (feature `pool`) |
//! | `Utopia\Database\Hook\Mongo\{Read, Permission, Tenant}` | [`hook::mongo`] |
//! | `Utopia\Database\Builder\*` | [`builder`] (`utopia-query` builders with the database's flavor and scope) |
//! | `Adapter\SQL`, `Adapter\{Postgres, MariaDB, MySQL, SQLite}`, `Adapter\SQL\*`, `PDO` | [`adapter::sql`] ([`adapter::sql::Sql`], [`adapter::sql::Engine`], [`adapter::sql::driver`]) |
//! | `Adapter\Feature\*` | [`adapter::Feature`], [`adapter::Casting`], [`adapter::Connection`], [`adapter::QueryBuilder`], [`adapter::RawQuery`], [`adapter::Relationships`], [`adapter::Schemaless`], [`adapter::Spatial`], [`adapter::Timeouts`], [`adapter::Upserts`] |
//! | `Utopia\Database\Validator\*` | [`validator`] |
//! | `Utopia\Database\Database` and its traits | [`Database`] (its constants and `internalAttributesFor()` in [`database`]), [`database::Hook`] (what `addHook()` takes), [`database::Filter`] (`addFilter()`), [`database::Callback`] (`onNext`), [`database::Context`] (an invalidation scope) |
//! | `Utopia\Database\Cache\*` | [`cache::Query`], [`cache::Invalidator`], [`cache::Mutation`], [`cache::Scope`], [`cache::Entry`], [`cache::Epoch`], [`cache::Region`] |
//! | `Hook\Permissions`, `Hook\Relationships`, `Hook\Cascade`, `Hook\Preparation`, `Hook\PreparedCreate` | [`hook::Permissions`], [`hook::relationships::Relationships`], [`hook::relationships::Cascade`], [`hook::relationships::Preparation`], [`hook::relationships::PreparedCreate`] |
//! | `Utopia\Database\Mirror`, `Mirror\Filter`, `Mirror\Failure` | [`mirror::Mirror`] (a [`Database`] that is one: [`mirror::Mirror::of`]), [`mirror::Filter`], [`mirror::Failure`] (`onError()`'s callbacks: [`mirror::ErrorCallback`]) |
//! | `Utopia\Database\Exception` and `Exception\*` | [`Error`], [`Kind`] |
//! | PHP values (`mixed`) | [`Value`] (`php_std::Value` with [`value::Ext`]); query values are [`utopia_query::Value`] (see [`value`]) |

#![warn(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(feature = "engine")]
mod macros;

#[cfg(feature = "engine")]
pub mod adapter;
#[cfg(feature = "engine")]
pub mod aggregation;
#[cfg(feature = "engine")]
pub mod attribute;
#[cfg(feature = "engine")]
pub mod builder;
#[cfg(feature = "engine")]
pub mod cache;
#[cfg(feature = "engine")]
pub mod capability;
#[cfg(feature = "engine")]
pub mod change;
#[cfg(feature = "engine")]
pub mod collection;
#[cfg(feature = "engine")]
pub mod connection;
#[cfg(feature = "engine")]
pub mod cooperative;
#[cfg(feature = "engine")]
pub mod database;
pub mod datetime;
#[cfg(feature = "engine")]
pub mod document;
// The marks are set and read by the engine's modules.
#[cfg_attr(not(feature = "engine"), allow(dead_code))]
pub mod error;
#[cfg(feature = "engine")]
pub mod event;
#[cfg(feature = "engine")]
pub mod filter;
#[cfg(feature = "engine")]
pub mod hook;
pub mod id;
#[cfg(feature = "engine")]
pub mod index;
#[cfg(feature = "engine")]
pub mod mirror;
#[cfg(feature = "engine")]
pub mod operator;
pub mod permission;
#[cfg(feature = "engine")]
pub mod preimage;
pub mod phase;
#[cfg(feature = "engine")]
pub mod profiler;
#[cfg(feature = "engine")]
pub mod query;
#[cfg(feature = "engine")]
pub mod relationship;
pub mod role;
#[cfg(feature = "engine")]
pub mod rounding;
#[cfg(feature = "engine")]
pub mod schema;
#[cfg(feature = "engine")]
mod serialize;
#[cfg(feature = "engine")]
pub mod state;
#[cfg(feature = "engine")]
pub mod storage;
pub mod validator;
#[cfg(feature = "engine")]
pub mod value;

#[cfg(feature = "engine")]
pub use adapter::Adapter;
#[cfg(feature = "engine")]
pub use attribute::Attribute;
#[cfg(feature = "engine")]
pub use capability::Capability;
#[cfg(feature = "engine")]
pub use change::Change;
#[cfg(feature = "engine")]
pub use collection::Collection;
#[cfg(feature = "engine")]
pub use database::{Database, WeakDatabase};
#[cfg(feature = "engine")]
pub use document::Document;
pub use error::{Error, Kind, Result};
#[cfg(feature = "engine")]
pub use event::Event;
#[cfg(feature = "engine")]
pub use index::Index;
#[cfg(feature = "engine")]
pub use operator::Operator;
pub use permission::{Permission, PermissionType};
#[cfg(feature = "engine")]
pub use preimage::Preimage;
#[cfg(feature = "engine")]
pub use profiler::Profiler;
#[cfg(feature = "engine")]
pub use query::Query;
#[cfg(feature = "engine")]
pub use relationship::Relationship;
pub use role::Role;
#[cfg(feature = "engine")]
pub use validator::authorization::Authorization;
#[cfg(feature = "engine")]
pub use value::{Array, Value};
