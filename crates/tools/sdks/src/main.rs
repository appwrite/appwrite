//! The `sdks` command, which generates, pushes and releases the SDKs.
//! `docs/tutorials/release-sdks.md` describes a release.
//!
//! Besides the options of a release it takes:
//!
//! - `--root`: the directory with `app/` and `docs/`, which the command reads
//!   and writes (default: the current one)
//! - `--overlay`: a JSON file with changes to `app/config/sdks.json`, see
//!   [`config`]

mod config;
mod console;
mod error;
mod file;
mod git;
mod language;
mod options;
mod process;
mod publication;
mod release;
mod sdks;
mod text;

use std::{env, process::ExitCode};

use error::{Error, Result};
use options::Options;

fn main() -> ExitCode {
    match Options::parse(env::args().skip(1)).and_then(|options| sdks::run(&options)) {
        Ok(code) => code,
        Err(error) => {
            console::error(&error.to_string());
            ExitCode::FAILURE
        }
    }
}
