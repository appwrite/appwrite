//! The line `span::install` logs at startup: whether Sentry reporting is on, without the DSN.
//!
//! One test: the environment and the exporters are the process's.

use std::io::Write;
use std::sync::{Arc, Mutex};

/// What `tracing` writes while the test runs.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn take(&self) -> Vec<String> {
        let bytes = std::mem::take(&mut *self.0.lock().unwrap());
        String::from_utf8_lossy(&bytes).lines().map(str::to_owned).collect()
    }
}

const PROJECT: &str = "4242424242";
const KEY: &str = "5e7c1a9d0b3f4e6a";
const HOST: &str = "sentry.startup-log.example.com";

fn installed(captured: &Captured, config: Option<&str>) -> String {
    match config {
        // SAFETY: the only test in this binary, so no other test's thread touches the environment, and nothing it starts reads the variable concurrently.
        Some(config) => unsafe { std::env::set_var("_APP_LOGGING_CONFIG", config) },
        // SAFETY: as above.
        None => unsafe { std::env::remove_var("_APP_LOGGING_CONFIG") },
    }
    appwrite_core::span::install();
    let lines = captured.take();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = lines.into_iter().next().unwrap();
    assert!(line.contains("INFO"), "{line}");
    assert!(line.contains("error reporting"), "{line}");
    for secret in [PROJECT, KEY, HOST] {
        assert!(!line.contains(secret), "{line}");
    }
    line
}

#[test]
fn install_logs_whether_sentry_reporting_is_on() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let off = installed(&captured, None);
    assert!(off.contains("sentry=false"), "{off}");

    let on = installed(&captured, Some(&format!("sentry://{PROJECT}:{KEY}@{HOST}/")));
    assert!(on.contains("sentry=true"), "{on}");

    for invalid in [format!("https://{KEY}@{HOST}/{PROJECT}"), format!("sentry://{PROJECT}@{HOST}/")] {
        let line = installed(&captured, Some(&invalid));
        assert!(line.contains("sentry=false"), "{line}");
    }

    let off = installed(&captured, None);
    assert!(off.contains("sentry=false"), "{off}");
}
