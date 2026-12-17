A service reads its settings from the environment, from a file, or from both. This crate loads them into a struct you declare: each field names where it is read from and the validator its value must pass, and a service that starts has a configuration that is complete and valid. This guide covers the common tasks.

## Declare a configuration

Derive `Config` on a struct. Each field has a `#[key(...)]` with the environment variable it is read from, optionally a validator, and optionally a default. A validator returns the value in its type, so `Port` fills a `u16`. A field with no default is required.

```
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
# Ok::<(), utopia_config::Errors>(())
```

```php
use Utopia\Config\Attribute\Key;
use Utopia\Config\Config;
use Utopia\Config\Parser\None;
use Utopia\Config\Source\Environment;
use Utopia\Validator\Port;
use Utopia\Validator\Text;

class Redis
{
    #[Key('_APP_REDIS_HOST', new Text(253), required: false)]
    public string $host = 'redis';

    #[Key('_APP_REDIS_PORT', new Port(), required: false)]
    public int $port = 6379;
}

$redis = Config::load(new Environment(), new None(), Redis::class);
```

## Read a YAML file under the environment

An environment variable has a flat name and a file is a tree, so a field has a key for each: `env`, and `path`, the field's place in the file with its keys joined by dots. Pass the sources in ascending priority: for each field, the last source that holds it wins.

```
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
# std::fs::remove_file(&path).unwrap();
# Ok::<(), utopia_config::Errors>(())
```

```php
use Utopia\Config\Config;
use Utopia\Config\Parser\YAML;
use Utopia\Config\Source\File;

// PHP loads from one source: a class is read from the file or from the environment.
$redis = Config::load(new File('/etc/app/config.yaml'), new YAML(), Redis::class);
```

`File::new(path, Yaml).optional()` holds nothing when the file does not exist, instead of failing the load.

## Leave values out, and read lists

An `Option` field is `None` when no source holds it. A `Vec` field is a YAML sequence, or text split on commas, which is how an environment variable holds a list. A field with no validator is parsed from the value's text by its type's `FromStr`. `env = [...]` reads the first variable that is set.

```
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
# Ok::<(), utopia_config::Errors>(())
```

```php
use Utopia\Config\Attribute\Key;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Worker
{
    #[Key('_APP_REGION', new Nullable(new WhiteList(['fra', 'nyc'])), required: false)]
    public ?string $region = null;

    /** @var array<string> */
    #[Key('_APP_QUEUES', new ArrayList(new Text(64)), required: true)]
    public array $queues;
}
```

## Report every problem at once

A load that fails returns every problem, not the first one, so a deployment is fixed in one pass. Each names the variable or the path and the source it came from, with the validator's description. It never quotes the value, which may be a password.

```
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

```php
use Utopia\Config\Exception\Load;

try {
    $redis = Config::load(new Environment(), new None(), Redis::class);
} catch (Load $error) {
    echo $error->getMessage(), "\n"; // the first problem
}
```

## Keep secrets out of logs

Wrap a field in `Secret` and printing the configuration with `{:?}` shows `***` in its place. Give it no `path` and a file cannot set it.

```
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
# Ok::<(), utopia_config::Errors>(())
```

```php
// PHP has no twin: mark the parameter that takes the value #[\SensitiveParameter].
```

## Nest configurations

A field marked `#[config]` is a configuration of its own, so several services share one `Redis`. Its keys are whole, as every key is: a path starts at the root of the file wherever the struct is nested, as an environment variable's name does.

```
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
# std::fs::remove_file(&path).unwrap();
# Ok::<(), utopia_config::Errors>(())
```

```php
use Utopia\Config\Attribute\ConfigKey;
use Utopia\Config\Attribute\Key;
use Utopia\Validator\Text;

class Worker
{
    #[Key('queue', new Text(64), required: true)]
    public string $queue;

    #[ConfigKey]
    public Redis $redis;
}
```
