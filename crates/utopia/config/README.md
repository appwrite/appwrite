# Utopia Config

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Typed application configuration: a struct loaded from environment variables and YAML files, each field checked by a Utopia validator.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-config = { git = "https://github.com/appwrite/appwrite" }
utopia-validators = { git = "https://github.com/appwrite/appwrite" }
```

A service reads its settings from the environment, from a file, or from both. This crate loads them into a struct you declare: each field names where it is read from and the validator its value must pass, and a service that starts has a configuration that is complete and valid. This guide covers the common tasks.

## Declare a configuration

Derive `Config` on a struct. Each field has a `#[key(...)]` with the environment variable it is read from, optionally a validator, and optionally a default. A validator returns the value in its type, so `Port` fills a `u16`. A field with no default is required.

```rust
use utopia_config::{Config, Environment};
use utopia_validators::{Port, Text};

#[derive(Config)]
struct Redis {
    #[key(env = "_APP_REDIS_HOST", Text::new(253), default = "redis")]
    host: String,
    #[key(env = "_APP_REDIS_PORT", Port, default = 6379)]
    port: u16,
}

// `Environment::new()` reads the variables of the process.
let environment = Environment::from_iter([("_APP_REDIS_PORT", "6380")]);
let redis = Redis::load(&[&environment])?;

assert_eq!(redis.host, "redis");
assert_eq!(redis.port, 6380);
```

## Read a YAML file under the environment

An environment variable has a flat name and a file is a tree, so a field has a key for each: `env`, and `path`, the field's place in the file with its keys joined by dots. Pass the sources in ascending priority: for each field, the last source that holds it wins.

```rust
use utopia_config::{Config, Environment, File, Yaml};
use utopia_validators::{Port, Text};

#[derive(Config)]
struct Redis {
    #[key(env = "_APP_REDIS_HOST", path = "redis.host", Text::new(253), default = "redis")]
    host: String,
    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Port, default = 6379)]
    port: u16,
}

let path = std::env::temp_dir().join("utopia-config-guide.yaml");
std::fs::write(&path, "redis:\n  host: cache.internal\n  port: 6380\n").unwrap();

let file = File::new(&path, Yaml);
let environment = Environment::from_iter([("_APP_REDIS_PORT", "6381")]);
let redis = Redis::load(&[&file, &environment])?;

assert_eq!(redis.host, "cache.internal"); // from the file
assert_eq!(redis.port, 6381);             // the environment is later, so it wins
```

`File::new(path, Yaml).optional()` holds nothing when the file does not exist, instead of failing the load.

## Leave values out, and read lists

An `Option` field is `None` when no source holds it. A `Vec` field is a YAML sequence, or text split on commas, which is how an environment variable holds a list. A field with no validator is parsed from the value's text by its type's `FromStr`. `env = [...]` reads the first variable that is set.

```rust
use utopia_config::{Config, Environment};
use utopia_validators::WhiteList;

#[derive(Config)]
struct Worker {
    #[key(env = "_APP_REGION", WhiteList::new(&["fra", "nyc"]))]
    region: Option<String>,
    #[key(env = "_APP_WORKERS", default = 4)]
    workers: usize,
    #[key(env = ["_APP_QUEUES_WORKER", "_APP_QUEUES"])]
    queues: Vec<String>,
}

let environment = Environment::from_iter([("_APP_QUEUES", "mails, webhooks")]);
let worker = Worker::load(&[&environment])?;

assert_eq!(worker.region, None);
assert_eq!(worker.workers, 4);
assert_eq!(worker.queues, ["mails", "webhooks"]);
```

## Report every problem at once

A load that fails returns every problem, not the first one, so a deployment is fixed in one pass. Each names the variable or the path and the source it came from, with the validator's description. It never quotes the value, which may be a password.

```rust
use utopia_config::{Config, Environment};
use utopia_validators::Port;

#[derive(Config, Debug)]
struct Redis {
    #[key(env = "_APP_REDIS_HOST")]
    host: String,
    #[key(env = "_APP_REDIS_PORT", Port)]
    port: u16,
}

let environment = Environment::from_iter([("_APP_REDIS_PORT", "70000")]);
let errors = Redis::load(&[&environment]).unwrap_err();

assert_eq!(
    errors.to_string(),
    "Invalid configuration: _APP_REDIS_HOST: Value is required; \
     _APP_REDIS_PORT (environment): Value must be a port between 1 and 65535",
);
```

## Keep secrets out of logs

Wrap a field in `Secret` and printing the configuration with `{:?}` shows `***` in its place. Give it no `path` and a file cannot set it.

```rust
use utopia_config::{Config, Environment, Secret};

#[derive(Config, Debug)]
struct Redis {
    #[key(env = "_APP_REDIS_PASS")]
    pass: Secret<String>,
}

let environment = Environment::from_iter([("_APP_REDIS_PASS", "hunter2")]);
let redis = Redis::load(&[&environment])?;

assert_eq!(format!("{redis:?}"), "Redis { pass: *** }");
assert_eq!(redis.pass.expose(), "hunter2");
```

## Nest configurations

A field marked `#[config]` is a configuration of its own, so several services share one `Redis`. Its keys are whole, as every key is: a path starts at the root of the file wherever the struct is nested, as an environment variable's name does.

```rust
use utopia_config::{Config, File, Yaml};
use utopia_validators::Port;

#[derive(Config)]
struct Redis {
    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Port, default = 6379)]
    port: u16,
}

#[derive(Config)]
struct Worker {
    #[key(env = "_APP_QUEUE", path = "queue")]
    queue: String,
    #[config]
    redis: Redis,
}

let path = std::env::temp_dir().join("utopia-config-guide-nested.yaml");
std::fs::write(&path, "queue: mails\nredis:\n  port: 6380\n").unwrap();

let worker = Worker::load(&[&File::new(&path, Yaml)])?;

assert_eq!(worker.queue, "mails");
assert_eq!(worker.redis.port, 6380);
```

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/config`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/config). Run these commands from a checkout of it. The [contributing guide](https://utopia-docs.appwrite.network/contributing) covers each step.

### Test

```bash
cargo test -p utopia-config
cargo clippy -p utopia-config --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

This crate is [`utopia-php/config`](https://github.com/appwrite/appwrite/tree/main/packages/config) for Rust services; the PHP extension does not serve it. It differs where Rust services need it to: a field has a key per kind of source (`env` and `path`), sources are layered, a validator returns the value in its type, and a failed load reports every problem.

## License

BSD-3-Clause. See [LICENSE](LICENSE).
