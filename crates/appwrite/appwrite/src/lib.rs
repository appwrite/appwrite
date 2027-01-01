//! Select the service and library features your application uses. Only
//! `core` is enabled by default. Disable defaults for standalone tasks.
//! Backend features such as `utopia-storage-s3` also enable their library.
//! Cache, circuit breaker, feed and storage expose upstream defaults separately.

#[cfg(feature = "account")]
pub use appwrite_account as account;
#[cfg(feature = "advisor")]
pub use appwrite_advisor as advisor;
#[cfg(feature = "alerts")]
pub use appwrite_alerts as alerts;
#[cfg(feature = "avatars")]
pub use appwrite_avatars as avatars;
#[cfg(feature = "console")]
pub use appwrite_console as console;
#[cfg(feature = "core")]
pub use appwrite_core as core;
#[cfg(feature = "databases")]
pub use appwrite_databases as databases;
#[cfg(feature = "functions")]
pub use appwrite_functions as functions;
#[cfg(feature = "health")]
pub use appwrite_health as health;
#[cfg(feature = "locale")]
pub use appwrite_locale as locale;
#[cfg(feature = "messaging")]
pub use appwrite_messaging as messaging;
#[cfg(feature = "migrations")]
pub use appwrite_migrations as migrations;
#[cfg(feature = "notifications")]
pub use appwrite_notifications as notifications;
#[cfg(feature = "ping")]
pub use appwrite_ping as ping;
#[cfg(feature = "presences")]
pub use appwrite_presences as presences;
#[cfg(feature = "project")]
pub use appwrite_project as project;
#[cfg(feature = "projects")]
pub use appwrite_projects as projects;
#[cfg(feature = "proxy")]
pub use appwrite_proxy as proxy;
#[cfg(feature = "reviews")]
pub use appwrite_reviews as reviews;
#[cfg(feature = "s3")]
pub use appwrite_s3 as s3;
#[cfg(feature = "sites")]
pub use appwrite_sites as sites;
#[cfg(feature = "storage")]
pub use appwrite_storage as storage;
#[cfg(feature = "teams")]
pub use appwrite_teams as teams;
#[cfg(feature = "tokens")]
pub use appwrite_tokens as tokens;
#[cfg(feature = "users")]
pub use appwrite_users as users;
#[cfg(feature = "vcs")]
pub use appwrite_vcs as vcs;
#[cfg(feature = "videos")]
pub use appwrite_videos as videos;
#[cfg(feature = "webhooks")]
pub use appwrite_webhooks as webhooks;
#[cfg(feature = "worker")]
pub use appwrite_worker as worker;
#[cfg(feature = "php-std")]
pub use php_std;
#[cfg(feature = "task-schedule-alerts")]
pub use task_schedule_alerts;
#[cfg(feature = "task-schedule-executions")]
pub use task_schedule_executions;
#[cfg(feature = "task-schedule-functions")]
pub use task_schedule_functions;
#[cfg(feature = "task-schedule-messages")]
pub use task_schedule_messages;
#[cfg(feature = "task-stats-resources")]
pub use task_stats_resources;
#[cfg(feature = "worker-functions")]
pub use worker_functions;

#[cfg(feature = "worker-jobs")]
pub use appwrite_jobs as worker_jobs;

/// Utopia libraries, each enabled by the corresponding `utopia-*` feature.
pub mod utopia {
    #[cfg(feature = "utopia-abuse")]
    pub use utopia_abuse as abuse;
    #[cfg(feature = "utopia-async")]
    pub use utopia_async as r#async;
    #[cfg(feature = "utopia-auth")]
    pub use utopia_auth as auth;
    #[cfg(feature = "utopia-cache")]
    pub use utopia_cache as cache;
    #[cfg(feature = "utopia-cdn")]
    pub use utopia_cdn as cdn;
    #[cfg(feature = "utopia-circuit-breaker")]
    pub use utopia_circuit_breaker as circuit_breaker;
    #[cfg(feature = "utopia-clickhouse")]
    pub use utopia_clickhouse as clickhouse;
    #[cfg(feature = "utopia-client")]
    pub use utopia_client as client;
    #[cfg(feature = "utopia-config")]
    pub use utopia_config as config;
    #[cfg(feature = "utopia-database")]
    pub use utopia_database as database;
    #[cfg(feature = "utopia-dns")]
    pub use utopia_dns as dns;
    #[cfg(feature = "utopia-domains")]
    pub use utopia_domains as domains;
    #[cfg(feature = "utopia-dsn")]
    pub use utopia_dsn as dsn;
    #[cfg(feature = "utopia-emails")]
    pub use utopia_emails as emails;
    #[cfg(feature = "utopia-feed")]
    pub use utopia_feed as feed;
    #[cfg(feature = "utopia-geo")]
    pub use utopia_geo as geo;
    #[cfg(feature = "utopia-http")]
    pub use utopia_http as http;
    #[cfg(feature = "utopia-lock")]
    pub use utopia_lock as lock;
    #[cfg(feature = "utopia-mongo")]
    pub use utopia_mongo as mongo;
    #[cfg(feature = "utopia-pools")]
    pub use utopia_pools as pools;
    #[cfg(feature = "utopia-query")]
    pub use utopia_query as query;
    #[cfg(feature = "utopia-queue")]
    pub use utopia_queue as queue;
    #[cfg(feature = "utopia-schedule")]
    pub use utopia_schedule as schedule;
    #[cfg(feature = "utopia-span")]
    pub use utopia_span as span;
    #[cfg(feature = "utopia-storage")]
    pub use utopia_storage as storage;
    #[cfg(feature = "utopia-system")]
    pub use utopia_system as system;
    #[cfg(feature = "utopia-telemetry")]
    pub use utopia_telemetry as telemetry;
    #[cfg(feature = "utopia-user-agent")]
    pub use utopia_user_agent as user_agent;
    #[cfg(feature = "utopia-validators")]
    pub use utopia_validators as validators;
}
