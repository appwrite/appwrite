//! A service's end-to-end tests live in `tests/e2e/Services/<Service>/`: one `<Service>Base.php` trait of
//! per-endpoint methods and the `<Service>{Console,Custom}{Client,Server}Test.php` classes that use it, so
//! the same endpoint test runs on every backend and platform. Feature- and backend-specific files,
//! subfolders and helpers belong elsewhere (helpers in `tests/e2e/Support/<Service>/`).
use std::fs;
use std::path::Path;

const SUFFIXES: &[&str] = &[
    "Base.php",
    "ConsoleClientTest.php",
    "ConsoleServerTest.php",
    "CustomClientTest.php",
    "CustomServerTest.php",
];

fn sorted_entries(directory: &Path) -> Vec<std::path::PathBuf> {
    let mut entries: Vec<_> = fs::read_dir(directory)
        .unwrap_or_else(|e| panic!("read {}: {e}", directory.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    entries
}

fn name(path: &Path) -> &str {
    path.file_name().and_then(|part| part.to_str()).unwrap_or_default()
}

#[test]
fn e2e_service_files_follow_the_layout() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/e2e/Services");
    let mut errors = Vec::new();
    for service in sorted_entries(&root) {
        if !service.is_dir() {
            errors.push(name(&service).to_string());
            continue;
        }
        let service_name = name(&service);
        for path in sorted_entries(&service) {
            let file = name(&path);
            let allowed = !path.is_dir()
                && file
                    .strip_prefix(service_name)
                    .is_some_and(|suffix| SUFFIXES.contains(&suffix));
            if !allowed {
                errors.push(format!("{service_name}/{file}"));
            }
        }
    }
    assert!(
        errors.is_empty(),
        "tests/e2e/Services/<Service>/ may only hold <Service>Base.php and \
         <Service>{{Console,Custom}}{{Client,Server}}Test.php. Fold tests into the service's per-endpoint \
         trait and scope classes, and move helpers to tests/e2e/Support/<Service>/:\n{}",
        errors.join("\n")
    );
}
