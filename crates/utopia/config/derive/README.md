# Utopia Config Derive

`#[derive(Config)]` for [`utopia-config`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/config), which re-exports it and documents its attributes. Depend on `utopia-config`, not on this crate.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives inside `utopia-config`, at [`crates/utopia/config/derive`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/config/derive). Its tests are `utopia-config`'s:

```bash
cargo test -p utopia-config
cargo clippy -p utopia-config-derive --all-targets -- -D warnings
```

## License

BSD-3-Clause. See [LICENSE](LICENSE).
