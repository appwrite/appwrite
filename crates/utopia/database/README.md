# Utopia Database

> [!IMPORTANT]
> This repository is a read-only mirror of [`crates/utopia/database`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/database) in [appwrite/appwrite](https://github.com/appwrite/appwrite). Development happens there — please open issues and pull requests against appwrite/appwrite.

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Document database: collections, attributes, indexes, documents, queries, permissions, relationships and tenancy over pluggable adapters (PostgreSQL, MariaDB, MySQL, SQLite, in-memory, Redis, Pool, Mirror).

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-database = { git = "https://github.com/utopia-rs/database" }
```

A document database over SQL: collections with typed attributes and indexes, documents carrying their own permissions, queries that filter, order and page them, relationships between collections, tenancy and caching. It is the Rust port of `utopia-php/database` 10.2.5, with the relationship indexes of 10.5.0 and 10.5.1 and the 10.5.1 rollback of a failed relationship update, and reads and writes the same schemas, rows and metadata, so a PHP service and a Rust service can work on one dataset. This guide covers the common tasks, then how the crate is built.

## Parse the queries of a list request

A request names its queries as JSON strings. `Query::parse` reads one, with PHP's errors for the malformed ones; `to_string` writes it back.

```rust
use utopia_database::Query;
use utopia_database::query::Method;

let query = Query::parse(r#"{"method":"equal","attribute":"name","values":["Ada","Grace"]}"#)?;
assert_eq!(query.method(), &Method::Equal);
assert_eq!(query.attribute(), "name");
assert_eq!(query.values().len(), 2);
assert_eq!(query.to_string()?, r#"{"method":"equal","attribute":"name","values":["Ada","Grace"]}"#);

let error = Query::parse(r#"{"method":"near","values":[]}"#).unwrap_err();
assert_eq!(error.message(), "Invalid query method: near");
```

## Give a document its permissions

Permissions are strings of a type and a role: `read("any")`, `update("user:ada")`. The helpers build them, and `ID::unique()` makes the ids PHP makes.

```rust
use utopia_database::helpers::{id, permission::Permission, role::Role};
use utopia_database::{Document, Value};

let mut profile = Document::default();
profile.set("$id", Value::from(id::unique()?.as_str()));
profile.set(
    "$permissions",
    Value::Array(
        [Permission::read(&Role::any()), Permission::update(&Role::user("ada", ""))]
            .into_iter()
            .map(|p| Value::from(p.as_str()))
            .collect(),
    ),
);
profile.set("name", Value::from("Ada"));

assert_eq!(profile.id().len(), 20);
assert_eq!(profile.read(), vec![r#"any"#.to_owned()]);
assert_eq!(profile.update(), vec![r#"user:ada"#.to_owned()]);
```

## Store and find documents

`Database` sits on an adapter (PostgreSQL here) and a cache. It creates the schema, checks every document against its collection before writing it, and checks permissions against the roles of its `Authorization`.

```rust
use std::sync::Arc;

use utopia_cache::{Cache, Memory};
use utopia_database::adapter::postgres::Postgres;
use utopia_database::query::Method;
use utopia_database::{Authorization, Database, Document, Query, Value};

utopia_async::Runtime::new()?.block_on(async {
    let adapter = Postgres::connect("postgres://root:password@localhost:5432/root").await?;
    let db = Database::new(Arc::new(adapter), Arc::new(Cache::from_dyn(Arc::new(Memory::new()))), Vec::new());
    let authorization = Authorization::new();
    authorization.add_role("any");
    db.set_authorization(Arc::new(authorization));
    db.set_database("guide")?.set_namespace("app")?;
    db.create(None).await?;

    let permissions = ["read(\"any\")", "create(\"any\")"].map(String::from).to_vec();
    db.create_collection("people", Vec::new(), Vec::new(), Some(permissions), false).await?;
    db.create_attribute("people", "name", Database::VAR_STRING, 128, true, Value::Null, true, false, None, Default::default(), Vec::new())
        .await?;

    let mut ada = Document::default();
    ada.set("$id", Value::from("ada"));
    ada.set("name", Value::from("Ada"));
    db.create_document("people", ada).await?;

    let found = db
        .find("people", vec![Query::new(Method::Equal, "name", vec![Value::from("Ada")])], Database::PERMISSION_READ)
        .await?;
    assert_eq!(found[0].id(), "ada");
    Ok::<_, Box<dyn std::error::Error>>(())
})?;
```

## How the crate is built

- **`Database`** (`database/`) is PHP's `Database` class split by area, one `impl Database` per file: the schema (settings and scopes, filters, cache keys, collections, attributes, indexes, metadata, transactions), documents (reads with the document cache, creates, updates, upserts, increments, deletes, finds, counts, sums, iteration) and relationships (one-to-one, one-to-many, many-to-one, many-to-many: their attributes, junction collections, population, writes, on-delete rules and relationship queries). A `Database` is a cheap clone: clones share the adapter, cache and settings, as PHP's references to one object do. Scoped settings (`skip_relationships`, `silent`, `with_tenant`, ...) take an async closure and restore the setting when it ends or is dropped.
- **Adapters** (`adapter/`) implement the `Adapter` trait: the SQL of one engine, its limits and capabilities. The SQL adapters (`adapter/sql`) run on one connection of the engine's own Rust driver (`adapter/sql/driver`): `Postgres` on `tokio-postgres` (the extended protocol, parameters sent as text for the server to type), `MariaDB` (feature `mariadb`; with `Flavor::MySQL` and feature `mysql`, PHP's `MySQL` subclass) on `mysql_async` (server-side prepared statements; a script without parameters over the text protocol) and `Sqlite` (feature `sqlite`) on `rusqlite` (bundled), each prepared and bound natively. A `driver::Config` says where to connect (`Config::postgres(host, port).user(..).password(..).database(..)`, `Config::from_url("mysql://...")`, `Config::memory()`). The drivers return typed values, which the adapters read as PHP's adapters read PDO's stringified fetches, so their documents are PHP's; driver errors keep the SQLSTATE and the engine's error number, so `processException()` maps them as PHP does. `Memory` (feature `memory`) keeps collections in PHP arrays, with PHP's array semantics, and journals for transactions.
- **Filters** (`database/filters.rs`) transform attribute values on the way to the adapter and back: the built-in `json`, `datetime` and the spatial, vector and object ones, plus any `Filter` registered globally (`Database::add_filter`) or for one database. Their signatures (the PHP closures' `file:line`) are part of document cache keys, so the keys match PHP's.
- **The cache** (`database/cache.rs`) keeps documents and query results under PHP's keys, in a `utopia_cache::Cache`. A Redis cache with PHP's Json or igbinary codec shares its entries (per-projection hash fields and generation leases included) with PHP.
- **Values**: attributes are PHP values (`Value`, `php_std::types::Value` extended with documents, queries and operators), so loose comparisons, key order and number formatting behave as in PHP.
- **Validators** (`validator/`): structure, queries, indexes, permissions, roles, keys, dates, spatial and vector values, each with PHP's messages.

`Query` here is `Utopia\Database\Query`, the database's own query model. `utopia-php/query`, a separate SQL builder converted as the `utopia-query` crate, overlaps with it only in name; the SQL adapters here compile their statements with its builders, as the PHP library does.

## Status

Every class and method of `utopia-php/database` 10.2.5 is ported, with the Memory, Redis, Pool, Mirror, MongoDB (feature `mongo`) and SQL (PostgreSQL, MariaDB, MySQL, SQLite) adapters. Of 10.5.0 and 10.5.1, only the relationship-index behaviour and how a failed `updateRelationship()` is rolled back are ported: a relationship attribute with a column can be indexed, unique indexes included; indexes follow a renamed column, and are shrunk or dropped when a column leaves a collection (deleting an attribute, a relationship or a collection, or flipping a one-to-one relationship to one-way); adapters report the indexes they share across tenants (`getSharedIndexes()`); and a failed `updateRelationship()` restores the indexes it shrank and renames the relationship back, reporting a rename that cannot be undone as an incomplete rollback with the original error as its cause. On MongoDB under shared tables, `updateRelationship()` renames the fields of each collection only on the documents of the tenant that owns that collection's definition, and fails before renaming anything when the tenant has neither its own definition nor one without a tenant; a user index that another tenant's definition lists stays on the old field, so it does not cover the renamed documents. On MongoDB, when `updateRelationship()` fails partway through renaming the fields or rebuilding the user indexes, the steps it took are undone in reverse order: the indexes it rebuilt are put back as the engine held them and the fields renamed back, before the error is reported, and a rollback step that fails is reported as an incomplete rollback naming the collections, with the original error as its cause. Of 10.5.2, both changes are ported: a deadlock a delete loses stays a retryable contention, and linking a stored document writes only what the caller sent, under the row's lock. Of the compat cases, the hand-written `core-Indexes` (and the shared-index cases of `core-Pool`, `core-Redis` and `core-Mongo`) cover its public API, and `Unit-Indexes-ShrinkTest`, written by hand, ports the library's `ShrinkTest` but for the tests the recorder lists in `NOT_PORTED`. The PostgreSQL, MariaDB, MySQL and MongoDB adapters are compared with PHP's on the library's own e2e suites, recorded as cases in `tests/compat/database/cases` and run against real servers by `bin/compat ci database@postgres`, `database@mariadb`, `database@mysql` and `database@mongo`. Nothing in Appwrite runs this crate yet beyond the classes the PHP extension serves (`Id`, `Role`, `Permission`, `DateTime`, and the `Key`, `Label` and `UID` validators).

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/database`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/database). Run these commands from a checkout of it. The [contributing guide](https://utopia-rs.dev/contributing) covers each step.

### Test

```bash
cargo test -p utopia-database
cargo clippy -p utopia-database --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

Replay the results PHP recorded for every case against Rust, without PHP:

```bash
COMPAT_SERVICES=1 COMPAT_LIB=database cargo test -p compat
```

Without `COMPAT_SERVICES=1` the cases that need a service are skipped.

Run every case on both runtimes, fuzz both with generated inputs, then run the whole conversion check. These need the dev stack (`docker compose up -d`):

```bash
tests/compat/database/services.sh up
bin/compat run database
bin/compat fuzz database
bin/compat check database
```

### Record the cases

The `Scope-*`, `MariaDB-*`, `MySQL-*`, `Mongo-*`, `Unit-*` and suite (`PostgresTest`, `PoolTest`, …) cases are recorded from the library's own tests, so every one can be recorded again after a `utopia-php/database` update:

```bash
docker compose build appwrite
tests/compat/database/services.sh up
bin/compat-record postgres CaseVariantUpsertTests
bin/compat-record units Validator/
```

`bin/compat-record <profile> [<file filter>]` runs one e2e suite in PHP through a recording database ([`tests/compat/database/recorder`](https://github.com/appwrite/appwrite/tree/main/tests/compat/database/recorder)), writes a case per test to the files the filter names (all of them without one), records their expectations with `bin/compat record database` and masks the join rows the server leaves tied. The profiles are `postgres`, `shared`, `pool`, `mirror`, `redis`, `shared-redis`, `sqlite`, `sqlite-shared`, `memory`, `mariadb`, `shared-mariadb`, `mysql`, `shared-mysql`, `mongo`, `mongo-shared` and `mongo-schemaless`; `units` records the unit tests instead. Each run reads the library from the dev image's `vendor/` (`COMPAT_IMAGE`, `appwrite-dev` by default), so build it from the `composer.lock` you record against. The tests a case cannot carry are listed with the reason in the recorder (`NOT_PORTED`) or waived in [`tests/compat/database/spec.d`](https://github.com/appwrite/appwrite/tree/main/tests/compat/database/spec.d). `Adapter-MariaDB-*` and `Adapter-MySQL-*` are derived from the PostgreSQL `Adapter-*` cases by `python3 tests/compat/database/recorder/derive.py`; `core-*` cases are written by hand.

### Benchmark

```bash
bin/compat bench database
```

This times every benchmark on PHP and on a release build of Rust, both in containers on the dev stack. It fails if Rust is slower. Add `--write` to record the run in [`tests/compat/database/bench.json`](https://github.com/appwrite/appwrite/blob/main/tests/compat/database/bench.json). Run it on a quiet machine, one library at a time.

## License

The code is MIT, see [LICENSE](LICENSE). The SQLSTATE descriptions come from PHP's `ext/pdo/pdo_sqlstate.c`, under the [PHP License 3.01](LICENSE-PHP). This product includes PHP software, freely available from <http://www.php.net/software/>.
