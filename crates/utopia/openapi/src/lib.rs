//! Read OpenAPI 3.0 and 3.1 documents into one immutable, typed model.
//!
//! [`Specification::parse`] checks a JSON document and returns its metadata,
//! operations, schemas and ways to authenticate. Names keep the order of the
//! document, and every error names the JSON Pointer it was reading.
//!
//! ```
//! use utopia_openapi::{Specification, Version, model::Kind};
//!
//! let specification = Specification::parse(
//!     r##"{
//!         "openapi": "3.1.0",
//!         "info": {"title": "Pets", "version": "1.0.0"},
//!         "paths": {
//!             "/pets": {
//!                 "get": {
//!                     "operationId": "listPets",
//!                     "tags": ["pets"],
//!                     "responses": {"200": {"description": "The pets"}}
//!                 }
//!             }
//!         },
//!         "components": {"schemas": {"Name": {"type": ["string", "null"]}}}
//!     }"##,
//! )?;
//!
//! assert_eq!(specification.version, Version::V3_1);
//! assert_eq!(specification.operations_by_tag("pets").count(), 1);
//!
//! let name = &specification.schemas["Name"];
//! assert!(name.nullable);
//! assert!(matches!(name.kind, Kind::String(_)));
//! # Ok::<(), utopia_openapi::Error>(())
//! ```
//!
//! Schema references are left as they are, because schemas may be recursive.
//! [`Specification::resolve_schema`] follows one. Other references, to
//! parameters, responses, headers and examples, are followed while reading.
//!
//! # PHP
//!
//! This crate ports `utopia-php/openapi`, without its OpenAPI 2.0 reader.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Parser::parse($json)` | [`Specification::parse`] |
//! | `$specification->resolveSchema($schema)` | [`Specification::resolve_schema`] |
//! | `$specification->operations()`, `operationsByTag($tag)` | [`Specification::operations`], [`Specification::operations_by_tag`] |
//! | `StringSchema`, `ObjectSchema` and the other subclasses of `Schema` | [`model::Schema`] and its [`model::Kind`] |
//! | `$schema->enum` | [`model::Schema::values`] |
//! | `new CompositeSchema($composition, $schemas)` | [`model::Schema::composite`] |
//! | `$composite->stringEnum()`, `openStringEnumBranch()` | [`model::Schema::string_enum`], [`model::Schema::open_string_enum`] |
//! | `$composite->conditionalReferences()` | [`model::Schema::conditional_references`] |
//! | `ParseException` and its subclasses | [`Error`] |

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod error;
pub mod model;
mod parser;
mod specification;
mod version;

pub use error::{Error, Result};
pub use specification::Specification;
pub use version::Version;
