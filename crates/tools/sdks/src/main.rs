//! The `sdks` and `specs` commands, which generate what Appwrite publishes
//! about its API. `docs/tutorials/release-sdks.md` describes a release.
//!
//! Both take these options besides their own:
//!
//! - `--root`: the directory with `app/` and `docs/`, which the commands read
//!   and write (default: the current one)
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
mod specs;
mod text;

use std::{env, process::ExitCode};

use error::{Error, Result};
use options::Options;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            console::error(&error.to_string());
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode> {
    let mut arguments = env::args().skip(1);
    let command = arguments.next();
    let options = Options::parse(arguments)?;
    match command.as_deref() {
        Some("sdks") => sdks::run(&options),
        Some("specs") => specs::run(&options),
        _ => Err(Error::Message("Usage: sdks <sdks|specs> [--option=value...]".to_owned())),
    }
}
