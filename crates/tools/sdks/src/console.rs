//! Messages in the colours of `Utopia\Console`. Errors and warnings go to the
//! standard error.

use std::io::{Write, stderr, stdin, stdout};

pub fn log(message: &str) {
    let _ = writeln!(stdout(), "{message}");
}

pub fn success(message: &str) {
    log(&format!("\x1b[32m{message}\x1b[0m"));
}

pub fn info(message: &str) {
    log(&format!("\x1b[34m{message}\x1b[0m"));
}

pub fn warning(message: &str) {
    let _ = writeln!(stderr(), "\x1b[1;33m{message}\x1b[0m");
}

pub fn error(message: &str) {
    let _ = writeln!(stderr(), "\x1b[31m{message}\x1b[0m");
}

/// Asks for a line of text.
pub fn confirm(question: &str) -> String {
    log(question);
    let mut answer = String::new();
    let _ = stdin().read_line(&mut answer);
    crate::text::trim(&answer).to_owned()
}
