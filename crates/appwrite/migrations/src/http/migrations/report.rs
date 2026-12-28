use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result, shadow};
use serde_json::{Value, json};
use utopia_database::adapter::sql::driver::{Config, PinnedPostgres};
use utopia_database::value::to_text;

#[derive(Clone, Copy)]
pub(super) enum Source {
    Supabase,
    NHost,
}

impl appwrite_core::unported::Reason for Source {
    fn name(self) -> &'static str {
        "migrationSource"
    }
    fn message(self) -> &'static str {
        "Migration reports require a connection to the source."
    }
}

fn unavailable() -> Error {
    Error::with_message(
        ErrorType::MigrationProviderError,
        "Unable to connect to the migration source. Please verify your credentials and ensure the source is reachable from this server. Check for network restrictions such as firewalls, IP allowlists, or outbound connectivity limits.",
    )
}

pub(super) struct Database<'a> {
    pub host: &'a str,
    pub port: i64,
    pub name: &'a str,
    pub username: &'a str,
    pub password: &'a str,
}

pub(super) async fn read(
    ctx: &mut ActionContext<'_>,
    source: Source,
    endpoint: Option<&str>,
    database: Database<'_>,
    resources: &[String],
) -> Result<Reply> {
    if ctx.is_shadow() || shadow::dry_run().is_some() {
        return Err(ctx.refuse(source));
    }
    if let Some(endpoint) = endpoint {
        super::source::public(&super::source::host(endpoint)).await?;
    }
    let host = database.host.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B', '[', ']']);
    let address = appwrite_core::validators::public_url::address(host)
        .await?
        .map_err(|why| Error::with_message(ErrorType::GeneralArgumentInvalid, why))?;
    let port = u16::try_from(database.port).map_err(|_| unavailable())?;
    let config =
        Config::postgres(host, port).database(database.name).user(database.username).password(database.password);
    let includes = |key: &str| resources.is_empty() || resources.iter().any(|resource| resource == key);
    let mut fields = Vec::new();
    if includes("user") {
        fields.push(("user", "SELECT COUNT(*) FROM auth.users"));
    }
    const TABLES: &str = "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'public'";
    if includes("table") || includes("collection") {
        fields.push(("table", TABLES));
    }
    if includes("column") || includes("attribute") {
        fields.push(("column", "SELECT COUNT(*) FROM information_schema.columns WHERE table_schema = 'public'"));
    }
    if includes("index") {
        fields.push(("index", "SELECT COUNT(*) FROM pg_indexes WHERE schemaname = 'public'"));
    }
    if includes("row") || includes("document") {
        fields.push(("row", TABLES));
    }
    if includes("bucket") {
        fields.push(("bucket", "SELECT COUNT(*) FROM storage.buckets"));
    }
    if includes("file") {
        match source {
            Source::Supabase => {
                fields.push(("file", "SELECT COUNT(*) FROM storage.objects"));
                fields.push((
                    "size",
                    "SELECT COALESCE(SUM((metadata->>'size')::bigint), 0)::bigint FROM storage.objects",
                ));
            }
            Source::NHost => {
                fields.push(("file", "SELECT COUNT(*) FROM storage.files"));
                fields.push(("size", "SELECT COALESCE(SUM(size), 0)::bigint FROM storage.files"));
            }
        }
    }
    let mut connection = PinnedPostgres::connect(config, address).await.map_err(|_| unavailable())?;
    let mut report = defaults();
    report["database"] = json!(i64::from(includes("database")));
    for (field, sql) in fields {
        let count = scalar(&mut connection, sql).await?;
        if let Some(target) = report.get_mut(field) {
            *target = if field == "size" && count % 1_048_576 != 0 {
                json!(count as f64 / 1_048_576.0)
            } else if field == "size" {
                json!(count / 1_048_576)
            } else {
                json!(count)
            };
        }
    }
    Ok(ctx.ok(&report))
}

async fn scalar(connection: &mut PinnedPostgres, sql: &str) -> Result<i64> {
    let result = connection.query(sql).await.map_err(|_| unavailable())?;
    let value = result.rows.first().and_then(|row| row.first()).ok_or_else(unavailable)?;
    to_text(value).parse().map_err(|_| unavailable())
}

fn defaults() -> Value {
    let fields = [
        "user",
        "team",
        "membership",
        "database",
        "row",
        "file",
        "bucket",
        "function",
        "platform",
        "api-key",
        "project-variable",
        "webhook",
        "auth-methods",
        "project-protocols",
        "project-labels",
        "project-preferences",
        "project-services",
        "policies",
        "smtp",
        "rule",
        "project-email-template",
        "project-environment",
        "site",
        "provider",
        "topic",
        "subscriber",
        "message",
        "size",
        "oauth2-provider",
        "analytics-visitors",
        "analytics-pages",
        "analytics-entry-pages",
        "analytics-exit-pages",
        "analytics-sources",
        "analytics-utm-sources",
        "analytics-utm-mediums",
        "analytics-utm-campaigns",
        "analytics-countries",
        "analytics-regions",
        "analytics-cities",
        "analytics-devices",
        "analytics-browsers",
        "analytics-operating-systems",
        "analytics-event-names",
        "analytics-hostnames",
        "analytics-channels",
        "analytics-utm-contents",
        "analytics-utm-terms",
    ];
    let mut report = json!({"version":""});
    for field in fields {
        report[field] = json!(0);
    }
    report
}
