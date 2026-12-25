//! Each route's params, and the attributes its lists take, against the PHP that declares them
//! (`src/Appwrite/Platform/Modules/Videos/Http` and `Queries\Video*`). Paths, names, scopes and
//! labels are compared for every module by the server crate's `tests/labels.rs`.

use std::path::{Path, PathBuf};

use appwrite_core::database::collections::{Schema, VIDEO_CAPTIONS, VIDEO_CODECS, VIDEO_RENDITIONS, VIDEOS};
use appwrite_core::platform::Module;
use appwrite_videos::Videos;

fn source(path: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite").join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every action under `directory`.
fn actions(directory: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            actions(&path, found);
        } else {
            let source = std::fs::read_to_string(&path).unwrap();
            if source.contains("->setHttpPath('") {
                found.push(source);
            }
        }
    }
}

/// The quoted strings after each `marker`.
fn quoted<'a>(source: &'a str, marker: &str) -> Vec<&'a str> {
    source.split(marker).skip(1).filter_map(|rest| rest.split_once('\'').map(|(value, _)| value)).collect()
}

#[test]
fn every_action_has_a_route_with_its_params() {
    let mut php = Vec::new();
    let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite/Platform/Modules");
    actions(&modules.join("Videos/Http"), &mut php);
    let routes = Videos.routes();
    assert_eq!(routes.len(), php.len());
    for route in routes {
        let method = format!("HTTP_REQUEST_METHOD_{})", route.method().as_str());
        let action = php
            .iter()
            .find(|source| quoted(source, "->setHttpPath('") == [route.path()] && source.contains(&method))
            .unwrap_or_else(|| panic!("PHP has no {method} {}", route.path()));
        assert!(route.is_rust(), "{}", route.path());
        let spec = route.spec().unwrap();
        let params: Vec<&str> =
            spec["params"].as_array().unwrap().iter().map(|param| param["name"].as_str().unwrap()).collect();
        assert_eq!(params, quoted(action, "->param('"), "{} {}", route.method(), route.path());
    }
}

#[test]
fn the_lists_take_the_php_query_attributes() {
    let keys = |schema: &Schema| schema.attributes.iter().map(|(key, ..)| (*key).to_owned()).collect::<Vec<_>>();
    for (class, keys) in [
        ("Videos", keys(&VIDEOS)),
        ("VideoRenditions", keys(&VIDEO_RENDITIONS)),
        ("VideoCaptions", keys(&VIDEO_CAPTIONS)),
        ("VideoCodecs", (VIDEO_CODECS.attributes)().into_iter().map(|attribute| attribute.key).collect()),
    ] {
        let source = source(&format!("Utopia/Database/Validator/Queries/{class}.php"));
        let allowed = source.split_once("ALLOWED_ATTRIBUTES = [").unwrap().1.split_once("];").unwrap().0;
        let allowed: Vec<&str> = allowed.split('\'').skip(1).step_by(2).collect();
        assert_eq!(keys, allowed, "{class}");
    }
}
