//! Documents: the document cache, reads, finds and writes.
//!
//! PHP: `Trait\Documents` and `Trait\Cursors`.
//!
//! | File | PHP |
//! |---|---|
//! | `cache.rs` | the document cache: keys' epochs, purges, `withCache()`, the cached reads' helpers |
//! | `read.rs` | `getDocument()`, `get_documents()` (Rust only), `readDocument()`, `refetchDocuments()`, `applySelectFiltersToDocuments()`, the query validators |
//! | `find.rs` | `find()`, `findOne()`, `count()`, `sum()`, `aggregate()`, `cursor()`, joins |
//! | `cursors.rs` | `resolveCursor()` (`Trait\Cursors`) |
//! | `create.rs` | `createDocument()`, `createDocuments()`, `prepareCreate()`, `createPrepared()`, `authorize*()` |
//! | `update.rs` | `updateDocument()`, `updateDocuments()` |
//! | `upsert.rs` | `upsertDocument()`, `upsertDocuments()`, `upsertInBatches()`, `upsertBatch()`, `prepareUpsert()`, `lockDocumentsToUpsert()` |
//! | `upsert_race/` | (tests) `UpsertRaceTest` and its `Interleaving` harness |
//! | `numeric.rs` | `increaseDocumentAttribute()`, `decreaseDocumentAttribute()` |
//! | `delete.rs` | `deleteDocument()`, `deleteDocuments()`, `deleteBatch()`, `stillMatching()`, `withoutStored()` |
//! | `encrypted.rs` | the `encrypt` values the cache holds as stored: `Cache\Encrypted`, `decrypt()`, `hasEncrypted()` |
//! | `identities.rs` | (Rust only) the identities of documents whose independent decodes start with their read |
//! | `shared.rs` | (Rust only) the database reads that reads the cache cannot serve share |
//! | `relationship_queries.rs` | `validateRelationshipSelects()`, `withoutRelationshipQueries()` |

mod cache;
pub(crate) mod cached;
mod create;
#[cfg(all(test, feature = "sqlite"))]
mod created_sequence_tests;
mod cursors;
mod delete;
#[cfg(all(test, feature = "sqlite", feature = "memory"))]
mod digit_keys_tests;
pub(crate) mod encrypted;
#[cfg(all(test, feature = "memory"))]
mod encrypted_tests;
mod fills;
mod find;
#[cfg(test)]
mod find_tests;
#[cfg(all(test, feature = "sqlite", feature = "memory"))]
mod get_documents_tests;
mod identities;
pub(crate) mod joins;
#[cfg(all(test, feature = "memory"))]
mod memory_tests;
mod numeric;
#[cfg(test)]
mod queries_hook_tests;
mod read;
#[cfg(test)]
mod read_memory_tests;
mod relationship_queries;
pub(crate) mod repeats;
#[cfg(test)]
mod resolved_read_tests;
#[cfg(all(test, feature = "sqlite", feature = "memory"))]
mod rows_tests;
mod shared;
mod update;
mod upsert;
#[cfg(all(test, feature = "sqlite"))]
mod upsert_race;

pub(crate) use upsert::{Given, Working};
