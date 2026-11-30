//! Loading a derived config from the environment and from YAML files.

use std::path::PathBuf;

use utopia_config::{Config, Environment, File, Secret, Yaml};
use utopia_validators::{Boolean, Port, Range, Text, WhiteList};

#[derive(Config, Debug, PartialEq)]
struct Worker {
    #[key(env = "_APP_QUEUE_NAME", path = "queue.name", Text::new(64), default = "v1-worker")]
    queue: String,
    #[key(env = ["_APP_DB_WORKER", "_APP_DB"], path = "database.dsn")]
    database: Secret<String>,
    #[key(env = "_APP_RETENTION", path = "retention", Range::new(0, 100), default = 14)]
    retention: u64,
    #[key(env = "_APP_REGION", path = "region", WhiteList::new(&["fra", "nyc"]))]
    region: Option<String>,
    #[key(env = "_APP_DEBUG", path = "debug", Boolean, default = false)]
    debug: bool,
    #[key(env = "_APP_HOSTS", path = "hosts", Text::new(253), default = Vec::new())]
    hosts: Vec<String>,
    #[key(env = "_APP_WEIGHTS", path = "weights")]
    weights: Option<Vec<u8>>,
    #[config(path = "redis")]
    redis: Redis,
}

#[derive(Config, Debug, PartialEq)]
struct Redis {
    #[key(env = "_APP_REDIS_HOST", path = "host", Text::new(253), default = "redis")]
    host: String,
    #[key(env = "_APP_REDIS_PORT", path = "port", Port, default = 6379)]
    port: u16,
    // No path: a file cannot set it.
    #[key(env = "_APP_REDIS_PASS")]
    pass: Option<Secret<String>>,
}

/// A YAML file of this test, removed when dropped.
struct Yamled(PathBuf);

impl Yamled {
    fn new(name: &str, yaml: &str) -> Self {
        let path = std::env::temp_dir().join(format!("utopia-config-{}-{name}.yaml", std::process::id()));
        std::fs::write(&path, yaml).unwrap();
        Self(path)
    }

    fn file(&self) -> File {
        File::new(&self.0, Yaml)
    }
}

impl Drop for Yamled {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn environment<const N: usize>(variables: [(&str, &str); N]) -> Environment {
    Environment::from_iter(variables)
}

fn messages(errors: &utopia_config::Errors) -> Vec<String> {
    errors.iter().map(ToString::to_string).collect()
}

#[test]
fn defaults_fill_what_is_left_out() {
    let worker = Worker::load(&[&environment([("_APP_DB", "http://db")])]).unwrap();

    assert_eq!(
        worker,
        Worker {
            queue: "v1-worker".to_string(),
            database: Secret::new("http://db".to_string()),
            retention: 14,
            region: None,
            debug: false,
            hosts: Vec::new(),
            weights: None,
            redis: Redis { host: "redis".to_string(), port: 6379, pass: None },
        }
    );
}

#[test]
fn the_environment_is_read_by_name() {
    let worker = Worker::load(&[&environment([
        ("_APP_QUEUE_NAME", "v1-other"),
        ("_APP_DB_WORKER", "http://worker"),
        ("_APP_DB", "http://db"),
        ("_APP_RETENTION", "30"),
        ("_APP_REGION", "fra"),
        ("_APP_DEBUG", "true"),
        ("_APP_HOSTS", "a.internal, b.internal"),
        ("_APP_WEIGHTS", "1,2,3"),
        ("_APP_REDIS_PORT", "6380"),
        ("_APP_REDIS_PASS", "hunter2"),
    ])])
    .unwrap();

    assert_eq!(worker.queue, "v1-other");
    assert_eq!(worker.database.expose(), "http://worker", "the first name that is set wins");
    assert_eq!((worker.retention, worker.region.as_deref(), worker.debug), (30, Some("fra"), true));
    assert_eq!(worker.hosts, ["a.internal", "b.internal"]);
    assert_eq!(worker.weights, Some(vec![1, 2, 3]));
    assert_eq!((worker.redis.port, worker.redis.pass), (6380, Some(Secret::new("hunter2".to_string()))));
}

#[test]
fn an_empty_variable_is_not_set() {
    let worker =
        Worker::load(&[&environment([("_APP_DB_WORKER", ""), ("_APP_DB", "http://db"), ("_APP_REGION", "")])]).unwrap();

    assert_eq!((worker.database.expose().as_str(), worker.region), ("http://db", None));
}

#[test]
fn a_file_is_read_by_path() {
    let yaml = Yamled::new(
        "paths",
        "queue:\n  name: v1-file\ndatabase:\n  dsn: http://file\nretention: 30\nregion: nyc\ndebug: true\n\
         hosts: [a.internal, b.internal]\nweights:\n  - 1\n  - 2\nredis:\n  host: cache\n  port: 6380\n  pass: ignored\n",
    );

    let worker = Worker::load(&[&yaml.file()]).unwrap();

    assert_eq!((worker.queue.as_str(), worker.database.expose().as_str()), ("v1-file", "http://file"));
    assert_eq!((worker.retention, worker.region.as_deref(), worker.debug), (30, Some("nyc"), true));
    assert_eq!(
        (worker.hosts, worker.weights),
        (vec!["a.internal".to_string(), "b.internal".to_string()], Some(vec![1, 2]))
    );
    assert_eq!(worker.redis, Redis { host: "cache".to_string(), port: 6380, pass: None }, "pass has no path");
}

#[test]
fn a_later_source_wins_field_by_field() {
    let yaml = Yamled::new("layers", "database:\n  dsn: http://file\nretention: 30\nredis:\n  port: 6380\n");
    let environment = environment([("_APP_RETENTION", "7")]);

    let worker = Worker::load(&[&yaml.file(), &environment]).unwrap();
    assert_eq!((worker.retention, worker.redis.port, worker.database.expose().as_str()), (7, 6380, "http://file"));

    let worker = Worker::load(&[&environment, &yaml.file()]).unwrap();
    assert_eq!(worker.retention, 30);
}

#[test]
fn a_null_in_a_file_leaves_the_field_unset() {
    let yaml = Yamled::new("null", "database:\n  dsn: http://file\nregion: ~\nretention:\n");

    let worker = Worker::load(&[&yaml.file()]).unwrap();

    assert_eq!((worker.region, worker.retention), (None, 14));
}

#[test]
fn every_problem_is_reported() {
    let yaml = Yamled::new("problems", "retention: 101\nredis:\n  port: [1]\n");
    let environment = environment([("_APP_REGION", "lon"), ("_APP_WEIGHTS", "1,300"), ("_APP_DEBUG", "maybe")]);

    let errors = Worker::load(&[&yaml.file(), &environment]).unwrap_err();

    let file = yaml.0.display();
    assert_eq!(
        messages(&errors),
        [
            "_APP_DB_WORKER, _APP_DB, database.dsn: Value is required".to_string(),
            format!("retention ({file}): Value must be a valid range between 0 and 100"),
            "_APP_REGION (environment): Value must be one of (fra, nyc)".to_string(),
            "_APP_DEBUG (environment): Value must be a valid boolean".to_string(),
            "_APP_WEIGHTS (environment): Item 2: number too large to fit in target type".to_string(),
            format!("redis.port ({file}): Value must be a port between 1 and 65535"),
        ]
    );
    assert!(
        errors
            .to_string()
            .starts_with("Invalid configuration: _APP_DB_WORKER, _APP_DB, database.dsn: Value is required; ")
    );
}

#[test]
fn an_error_never_quotes_the_value() {
    let errors = Worker::load(&[&environment([("_APP_DB", "http://db"), ("_APP_REDIS_PORT", "hunter2")])]).unwrap_err();

    assert!(!errors.to_string().contains("hunter2"));
}

#[test]
fn a_file_that_cannot_be_read_fails_the_load() {
    let environment = environment([("_APP_DB", "http://db")]);
    let missing = std::env::temp_dir().join("utopia-config-no-such-file.yaml");

    let errors = Worker::load(&[&File::new(&missing, Yaml), &environment]).unwrap_err();
    assert_eq!(messages(&errors), [format!("{}: The file does not exist", missing.display())]);

    assert!(Worker::load(&[&File::new(&missing, Yaml).optional(), &environment]).is_ok());

    let broken = Yamled::new("broken", "retention: [1\n");
    let errors = Worker::load(&[&broken.file().optional(), &environment]).unwrap_err();
    assert_eq!(messages(&errors), [format!("{}: The file is not valid YAML", broken.0.display())]);

    let scalar = Yamled::new("scalar", "just text\n");
    let errors = Worker::load(&[&scalar.file(), &environment]).unwrap_err();
    assert_eq!(messages(&errors), [format!("{}: The file must hold a mapping", scalar.0.display())]);

    let empty = Yamled::new("empty", "# nothing yet\n");
    assert!(Worker::load(&[&empty.file(), &environment]).is_ok());
}

#[test]
fn a_secret_is_not_printed() {
    let worker = Worker::load(&[&environment([("_APP_DB", "http://user:hunter2@db")])]).unwrap();

    assert!(!format!("{worker:?}").contains("hunter2"));
}
