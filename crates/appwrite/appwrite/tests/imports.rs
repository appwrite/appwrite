//! Exercise the public paths as a downstream crate, including feature-only builds.

#[test]
fn public_imports_resolve() {
    #[cfg(feature = "account")]
    use appwrite::account as _;
    #[cfg(feature = "advisor")]
    use appwrite::advisor as _;
    #[cfg(feature = "alerts")]
    use appwrite::alerts as _;
    #[cfg(feature = "core")]
    use appwrite::core as _;
    #[cfg(feature = "databases")]
    use appwrite::databases as _;
    #[cfg(feature = "functions")]
    use appwrite::functions as _;
    #[cfg(feature = "health")]
    use appwrite::health as _;
    #[cfg(feature = "locale")]
    use appwrite::locale as _;
    #[cfg(feature = "messaging")]
    use appwrite::messaging as _;
    #[cfg(feature = "migrations")]
    use appwrite::migrations as _;
    #[cfg(feature = "notifications")]
    use appwrite::notifications as _;
    #[cfg(feature = "php-std")]
    use appwrite::php_std as _;
    #[cfg(feature = "ping")]
    use appwrite::ping as _;
    #[cfg(feature = "presences")]
    use appwrite::presences as _;
    #[cfg(feature = "proxy")]
    use appwrite::proxy as _;
    #[cfg(feature = "reviews")]
    use appwrite::reviews as _;
    #[cfg(feature = "sites")]
    use appwrite::sites as _;
    #[cfg(feature = "storage")]
    use appwrite::storage as _;
    #[cfg(feature = "task-schedule-alerts")]
    use appwrite::task_schedule_alerts as _;
    #[cfg(feature = "task-schedule-executions")]
    use appwrite::task_schedule_executions as _;
    #[cfg(feature = "task-schedule-functions")]
    use appwrite::task_schedule_functions as _;
    #[cfg(feature = "task-schedule-messages")]
    use appwrite::task_schedule_messages as _;
    #[cfg(feature = "task-stats-resources")]
    use appwrite::task_stats_resources as _;
    #[cfg(feature = "teams")]
    use appwrite::teams as _;
    #[cfg(feature = "users")]
    use appwrite::users as _;
    #[cfg(feature = "utopia-abuse")]
    use appwrite::utopia::abuse as _;
    #[cfg(feature = "utopia-async")]
    use appwrite::utopia::r#async as _;
    #[cfg(feature = "utopia-auth")]
    use appwrite::utopia::auth as _;
    #[cfg(feature = "utopia-cache")]
    use appwrite::utopia::cache as _;
    #[cfg(feature = "utopia-cdn")]
    use appwrite::utopia::cdn as _;
    #[cfg(feature = "utopia-circuit-breaker")]
    use appwrite::utopia::circuit_breaker as _;
    #[cfg(feature = "utopia-clickhouse")]
    use appwrite::utopia::clickhouse as _;
    #[cfg(feature = "utopia-client")]
    use appwrite::utopia::client as _;
    #[cfg(feature = "utopia-config")]
    use appwrite::utopia::config as _;
    #[cfg(feature = "utopia-database")]
    use appwrite::utopia::database as _;
    #[cfg(feature = "utopia-dns")]
    use appwrite::utopia::dns as _;
    #[cfg(feature = "utopia-domains")]
    use appwrite::utopia::domains as _;
    #[cfg(feature = "utopia-dsn")]
    use appwrite::utopia::dsn as _;
    #[cfg(feature = "utopia-emails")]
    use appwrite::utopia::emails as _;
    #[cfg(feature = "utopia-feed")]
    use appwrite::utopia::feed as _;
    #[cfg(feature = "utopia-geo")]
    use appwrite::utopia::geo as _;
    #[cfg(feature = "utopia-http")]
    use appwrite::utopia::http as _;
    #[cfg(feature = "utopia-lock")]
    use appwrite::utopia::lock as _;
    #[cfg(feature = "utopia-mongo")]
    use appwrite::utopia::mongo as _;
    #[cfg(feature = "utopia-pools")]
    use appwrite::utopia::pools as _;
    #[cfg(feature = "utopia-query")]
    use appwrite::utopia::query as _;
    #[cfg(feature = "utopia-queue")]
    use appwrite::utopia::queue as _;
    #[cfg(feature = "utopia-schedule")]
    use appwrite::utopia::schedule as _;
    #[cfg(feature = "utopia-span")]
    use appwrite::utopia::span as _;
    #[cfg(feature = "utopia-storage")]
    use appwrite::utopia::storage as _;
    #[cfg(feature = "utopia-system")]
    use appwrite::utopia::system as _;
    #[cfg(feature = "utopia-telemetry")]
    use appwrite::utopia::telemetry as _;
    #[cfg(feature = "utopia-user-agent")]
    use appwrite::utopia::user_agent as _;
    #[cfg(feature = "utopia-validators")]
    use appwrite::utopia::validators as _;
    #[cfg(feature = "videos")]
    use appwrite::videos as _;
    #[cfg(feature = "worker")]
    use appwrite::worker as _;
    #[cfg(feature = "worker-functions")]
    use appwrite::worker_functions as _;
}

// A re-export alone cannot supply the absolute paths emitted by procedural macros.
#[cfg(feature = "utopia-async")]
#[appwrite::utopia::r#async::test(runtime = appwrite::utopia::r#async)]
async fn async_attribute_uses_the_reexport() {
    appwrite::utopia::r#async::yield_now().await;
}

#[cfg(feature = "utopia-config")]
#[test]
fn config_derive_uses_the_reexport() {
    use appwrite::utopia::config::Config;

    #[derive(Config)]
    #[config(crate = appwrite::utopia::config)]
    struct Settings {
        #[key(path = "port", default = 80)]
        port: u16,
    }

    assert_eq!(Settings::load(&[]).unwrap().port, 80);
}
