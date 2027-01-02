use std::{
    path::{Path, PathBuf},
    process::Command,
};

use crate::{Error, Result, process::execute};

/// A repository in a directory.
pub struct Git {
    directory: PathBuf,
}

impl Git {
    pub fn new(directory: &Path) -> Self {
        Self { directory: directory.to_owned() }
    }

    pub fn run(&self, arguments: &[&str]) -> Result<String> {
        let output = execute(Command::new("git").args(arguments).current_dir(&self.directory));
        if output.success {
            return Ok(output.stdout);
        }
        let command = arguments.iter().map(|argument| quoted(argument)).collect::<Vec<_>>().join(" ");
        Err(Error::Message(format!("Command 'git {command}' failed (exit-code {}).", output.code)))
    }
}

/// An argument as a shell would need it, for a message.
fn quoted(argument: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-');
    if !argument.is_empty() && argument.bytes().all(plain) {
        return argument.to_owned();
    }
    format!("'{}'", argument.replace('\'', r"'\''"))
}
