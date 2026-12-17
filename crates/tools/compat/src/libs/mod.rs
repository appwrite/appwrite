//! Rust adapters, one module per library (`tests/compat/<lib>`).
//!
//! Each module exposes `OPS` (the operations it implements) and
//! `call(op, args, session)`. Add a library by adding its module here and to
//! [`LIBS`] and [`call`]. A module with benchmarks also exposes `BENCHES`
//! (name and description of each) and `bench(name, session)`, listed in
//! [`benches`] and [`bench`].

use serde_json::Value;

use crate::adapter::{Fault, OpResult, Session};
use crate::bench::Bench;

mod abuse;
mod auth;
pub mod database;
mod domains;
mod mqtt;
mod query;

/// Library ids (the `tests/compat/<lib>` directory names) and their operations.
pub const LIBS: &[(&str, &[&str])] = &[
    ("abuse", abuse::OPS),
    ("auth", auth::OPS),
    ("database", database::OPS),
    ("domains", &[]),
    ("mqtt", &[]),
    ("query", query::OPS),
];

/// Runs one operation of one library.
pub async fn call(lib: &str, op: &str, args: &Value, session: &mut Session) -> OpResult {
    match lib {
        "abuse" => abuse::call(op, args),
        "auth" => auth::call(op, args),
        "database" => database::call(op, args, session).await,
        "query" => query::call(op, args),
        _ => Err(Fault::new(format!("unknown library `{lib}`"))),
    }
}

/// The benchmarks of a library: name and what it times.
pub fn benches(lib: &str) -> &'static [(&'static str, &'static str)] {
    match lib {
        "abuse" => abuse::BENCHES,
        "auth" => auth::BENCHES,
        "database" => database::BENCHES,
        "domains" => domains::BENCHES,
        "mqtt" => mqtt::BENCHES,
        "query" => query::BENCHES,
        _ => &[],
    }
}

/// Sets up one benchmark of one library and returns the closure to time.
pub async fn bench(lib: &str, name: &str, session: &mut Session) -> Result<Bench, Fault> {
    match lib {
        "abuse" => abuse::bench(name),
        "auth" => auth::bench(name),
        "database" => database::bench(name, session).await,
        "domains" => domains::bench(name).await,
        "mqtt" => mqtt::bench(name),
        "query" => query::bench(name),
        _ => Err(Fault::new(format!("{lib}: no benchmarks"))),
    }
}
