Appwrite runs the crates through its PHP extension, `crates/extension`: each crate is registered as the PHP classes it replaces, and those classes' PHP source is removed from `packages/<name>`. The package's own PHP tests then run against Rust, so they are the parity test.

Each library's binding module declares a `Library` (`crates/extension/src/libraries.rs` lists them), which goes through two stages:

- `switchable: true`: the crate serves the classes only when the library is switched on, through `utopia.libraries` in the ini or `_APP_EXTENSION_LIBRARIES`. The PHP source stays to fall back to.
- stable (the default): the crate always serves the classes, and their PHP source is deleted.

`crates/extension/tests/libraries.expected` lists every class the extension registers by default. The Appwrite image builds and loads the extension; run its tests there:

```bash
docker compose build appwrite
docker compose exec appwrite php --ri utopia
docker compose exec appwrite crates/extension/tests/run.sh
```

`run.sh` runs each switchable library's PHP tests with Rust on, then its parity corpus (`tests/<name>.php`) on PHP and on Rust and diffs the two. The [extension's README](https://github.com/appwrite/appwrite/blob/main/crates/extension/README.md) covers loading it outside Appwrite.
