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

pub mod database;
pub(crate) mod replay;

/// Library ids (the `tests/compat/<lib>` directory names) and their operations.
pub const LIBS: &[(&str, &[&str])] = &[("database", database::OPS), ("emails", &[]), ("messaging", &[])];

/// Runs one operation of one library.
pub async fn call(lib: &str, op: &str, args: &Value, session: &mut Session) -> OpResult {
    match lib {
        "database" => database::call(op, args, session).await,
        _ => Err(Fault::new(format!("unknown library `{lib}`"))),
    }
}

/// The benchmarks of a library: name and what it times.
pub fn benches(lib: &str) -> &'static [(&'static str, &'static str)] {
    match lib {
        "database" => database::BENCHES,
        "emails" => &replay::EMAILS,
        "messaging" => &replay::MESSAGING,
        _ => &[],
    }
}

/// Sets up one benchmark of one library and returns the closure to time.
pub async fn bench(lib: &str, name: &str, session: &mut Session) -> Result<Bench, Fault> {
    match lib {
        "emails" | "messaging" => Ok(replay::setup(lib, name, false).await?.0),
        "database" => database::bench(name, session).await,
        _ => Err(Fault::new(format!("{lib}: no benchmarks"))),
    }
}
