//! Every way past a sanitizer known to us, one drawing each in `attacks/`: those of the advisories
//! for enshrined/svg-sanitize, rhukster/dom-sanitizer, ammonia and DOMPurify, and our own.

mod oracle;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use utopia_svg::{Error, Sanitizer};

fn attacks() -> Vec<(String, Vec<u8>)> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/attacks");
    let mut attacks: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.file_stem().unwrap().to_string_lossy().into_owned(), fs::read(path).unwrap()))
        .collect();
    attacks.sort();
    assert!(attacks.len() > 100);
    attacks
}

#[test]
fn no_attack_gets_through() {
    for (name, svg) in attacks() {
        let start = Instant::now();
        if let Ok(clean) = oracle::judge(&svg) {
            // It only stays as text.
            let text = ["script-entity", "script-title", "handler-value", "foreign-cdata"].contains(&name.as_str());
            assert!(text || !(clean.contains("alert") || clean.contains("evil")), "{name}: {clean}");
        }
        assert!(start.elapsed() < Duration::from_secs(5), "{name} takes too long");
    }
}

#[test]
fn a_drawing_that_repeats_itself_is_refused_or_cut() {
    for (name, svg) in attacks().into_iter().filter(|(name, _)| name.starts_with("repeat-")) {
        match (name.as_str(), utopia_svg::sanitize(&svg)) {
            ("repeat-depth", result) => assert_eq!(result, Err(Error::TooLarge)),
            ("repeat-entity", result) => assert!(matches!(result, Err(Error::Malformed { .. })), "{result:?}"),
            // Their links are not kept.
            ("repeat-use-case" | "repeat-use-encoded", result) => assert!(!result.unwrap().contains("href"), "{name}"),
            (_, result) => assert_eq!(result, Err(Error::TooComplex), "{name}"),
        }
    }
}

#[test]
fn allowing_links_allows_no_script() {
    let sanitizer = Sanitizer::new().links(true);
    let about_links = |name: &str| name.starts_with("link-") || name.starts_with("animation-");
    for (name, svg) in attacks().into_iter().filter(|(name, _)| about_links(name)) {
        let Ok(clean) = sanitizer.sanitize(&svg) else { continue };
        assert!(!clean.contains("alert") && !clean.contains("msgbox"), "{name}: {clean}");
        for link in clean.split("href=\"").skip(1) {
            let allowed = ["#", "data:image/png;", "https://evil.test/link\""];
            assert!(allowed.iter().any(|allowed| link.starts_with(allowed)), "{name}: {clean}");
        }
    }
}

#[test]
fn without_stylesheets_none_stays() {
    let sanitizer = Sanitizer::new().stylesheets(false);
    for (name, svg) in attacks() {
        if let Ok(clean) = sanitizer.sanitize(&svg) {
            assert!(!clean.contains("<style"), "{name}: {clean}");
        }
    }
}
