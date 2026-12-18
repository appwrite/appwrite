//! A service's end-to-end tests live in one `<Name>Base.php` trait of per-endpoint methods and in
//! `<Name>{Console,Custom}{Client,Server}Test.php` classes that use it, so the same endpoint test runs on
//! every backend and platform. Feature- and backend-specific files, and helpers, belong elsewhere.
use std::fs;
use std::path::Path;

const SUFFIXES: &[&str] = &[
    "Base.php",
    "ConsoleClientTest.php",
    "ConsoleServerTest.php",
    "CustomClientTest.php",
    "CustomServerTest.php",
];

fn follows_layout(name: &str) -> bool {
    SUFFIXES.iter().any(|suffix| {
        name.strip_suffix(suffix).is_some_and(|prefix| {
            prefix.chars().next().is_some_and(|first| first.is_ascii_uppercase())
                && prefix.chars().all(|c| c.is_ascii_alphanumeric())
        })
    })
}

fn misplaced(directory: &Path, errors: &mut Vec<String>) {
    let mut entries: Vec<_> = fs::read_dir(directory)
        .unwrap_or_else(|e| panic!("read {}: {e}", directory.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            misplaced(&path, errors);
            continue;
        }
        let name = path.file_name().and_then(|part| part.to_str()).unwrap_or_default();
        if !follows_layout(name) {
            errors.push(path.display().to_string());
        }
    }
}

#[test]
fn e2e_service_files_follow_the_layout() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/e2e/Services");
    let mut errors = Vec::new();
    misplaced(&root, &mut errors);
    let root = root.canonicalize().expect("tests/e2e/Services");
    let errors: Vec<_> = errors
        .iter()
        .map(|path| {
            let path = Path::new(path).canonicalize().expect("path");
            path.strip_prefix(&root).expect("under Services").display().to_string()
        })
        .collect();
    assert!(
        errors.is_empty(),
        "Files under tests/e2e/Services must be <Name>Base.php or <Name>{{Console,Custom}}{{Client,Server}}Test.php. \
         Fold the test into the service's per-endpoint trait, and move helpers out of the directory:\n{}",
        errors.join("\n")
    );
}
