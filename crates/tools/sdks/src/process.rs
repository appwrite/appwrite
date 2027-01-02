use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

use crate::{Error, Result, text::trim};

/// What a program printed.
pub struct Output {
    pub success: bool,
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    /// Both streams, the standard output first.
    pub fn text(&self) -> String {
        trim(&format!("{}\n{}", self.stdout, self.stderr)).to_owned()
    }
}

pub fn execute(command: &mut Command) -> Output {
    match command.stdin(Stdio::null()).output() {
        Ok(output) => Output {
            success: output.status.success(),
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        },
        Err(error) => Output {
            success: false,
            code: 127,
            stdout: String::new(),
            stderr: format!("{}: {error}", command.get_program().display()),
        },
    }
}

/// What a program printed, or nothing when it failed.
pub fn read(command: &mut Command) -> String {
    let output = execute(command);
    if output.success { trim(&output.stdout).to_owned() } else { String::new() }
}

pub fn gh(arguments: &[&str]) -> Command {
    let mut command = Command::new("gh");
    command.args(arguments);
    command
}

/// Copies files and directories, with the permissions and links of `cp -r`.
pub fn copy(source: &Path, target: &Path) -> Result<()> {
    let output = execute(Command::new("cp").arg("-r").arg(source).arg(target));
    if output.success { Ok(()) } else { Err(Error::Message(output.text())) }
}

/// Removes a directory, even one with read-only files.
pub fn remove(directory: &Path) {
    execute(Command::new("chmod").args(["-R", "u+w"]).arg(directory));
    let _ = fs::remove_dir_all(directory);
}
