//! Delivers platform notifications from the notifications queue.

use std::{process::ExitCode, sync::Arc};

use appwrite_core::{config::Config, platform::DefaultHooks};
use appwrite_notifications::worker::runtime::{Options, run};

fn main() -> ExitCode {
    run(Config::from_env(), Arc::new(DefaultHooks), Options::default())
}
