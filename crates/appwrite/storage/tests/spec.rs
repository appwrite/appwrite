//! Checks Storage's Rust query schemas against the PHP `Queries\*` validators (`Queries\Buckets`,
//! `Queries\Files`) that `Declaration` still exposes for OpenAPI/GraphQL schemas.

use std::path::{Path, PathBuf};

use appwrite_core::database::collections::{BUCKETS, FILES, Schema};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// `ALLOWED_ATTRIBUTES` of a `Queries\*` validator.
fn allowed(class: &str) -> Vec<String> {
    let path = root().join(format!("src/Appwrite/Utopia/Database/Validator/Queries/{class}.php"));
    let source = std::fs::read_to_string(path).unwrap();
    let list = source.split_once("ALLOWED_ATTRIBUTES = [").unwrap().1.split_once("];").unwrap().0;
    list.split('\'').skip(1).step_by(2).map(str::to_owned).collect()
}

fn keys(schema: &Schema) -> Vec<String> {
    schema.attributes.iter().map(|(key, _, _)| (*key).to_owned()).collect()
}

#[test]
fn the_lists_take_the_php_query_attributes() {
    assert_eq!(keys(&BUCKETS), allowed("Buckets"));
    assert_eq!(keys(&FILES), allowed("Files"));
}
