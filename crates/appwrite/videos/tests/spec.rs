//! The attributes the lists take, against the PHP validators that check the same queries in
//! GraphQL (`Queries\Video*`).

use std::path::{Path, PathBuf};

use appwrite_core::database::collections::{Schema, VIDEO_CAPTIONS, VIDEO_CODECS, VIDEO_RENDITIONS, VIDEOS};

fn source(path: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite").join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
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
