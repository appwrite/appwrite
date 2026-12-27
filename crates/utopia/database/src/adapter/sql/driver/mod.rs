//! The connection an SQL adapter runs on: one connection of the engine's
//! own Rust driver.
//!
//! | Engine | Driver | Statements |
//! |---|---|---|
//! | PostgreSQL (feature `postgres`) | `tokio-postgres` | extended protocol, parameters sent as text for the server to type |
//! | MariaDB, MySQL (feature `mariadb`) | `mysql_async` | text protocol, values written in as literals (as `pdo_mysql`'s emulated prepares) |
//! | SQLite (feature `sqlite`) | `rusqlite` | prepared and bound natively |
//!
//! [`Connection::query`] runs one statement and returns its [`Rows`] with
//! typed values ([`Value::Int`], [`Value::Float`], [`Value::Bool`],
//! [`Value::Str`] for text, dates and anything else, [`Value::Null`]);
//! [`Connection::batch`] runs a script of statements without parameters
//! (DDL, session settings). The adapters' `?` and `:name` placeholders are
//! rewritten into the engine's own (`$n` on PostgreSQL).
//!
//! Errors are [`Kind::Driver`] errors carrying the SQLSTATE
//! ([`Error::state`]) and, on MariaDB/MySQL and SQLite, the engine's error
//! number ([`Error::driver_code`]), which the adapters' `processException()`
//! maps and [`crate::connection::is_lost`] reads. Their messages read
//! `SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry ...`,
//! as PHP's adapters report the same server errors.
//!
//! The connection recovers as `Utopia\Database\PDO` does: a statement that
//! loses the connection outside a transaction reconnects (replaying the
//! [`Connection::configure`]d session) and runs again; inside one it
//! reconnects and refuses every statement until the caller rolls back.
//!
//! A MariaDB/MySQL connection that read a large row is renewed: a new
//! connection opens in the background, replaying the session, and the next
//! statement outside a transaction runs on it while the old one closes.
//!
//! # Examples
//!
//! ```no_run
//! # async fn demo() -> utopia_database::Result<()> {
//! use utopia_database::adapter::sql::driver::{Config, Connection, Param};
//! use utopia_database::value::Value;
//!
//! let config = Config::postgres("localhost", 5432).user("root").password("secret").database("app");
//! let mut connection = Connection::connect(config).await?;
//! let rows = connection.query("SELECT :id AS id", &[(Param::from(":id"), Value::from("abc"))]).await?;
//! assert_eq!(rows.rows[0][0], Value::from("abc"));
//! # Ok(()) }
//! ```

#[cfg(feature = "mariadb")]
mod mysql;
mod placeholders;
#[cfg(feature = "postgres")]
mod postgres;
#[cfg(feature = "sqlite")]
mod sqlite;
mod sqlstate;

use std::time::{Duration, Instant};

use futures_util::FutureExt;

use crate::error::{Error, Kind, Result};
use crate::phase;
use crate::value::Value;

pub(crate) use placeholders::Dialect;

/// A PostgreSQL connection to a pre-resolved address with TLS verification
/// against the original host name. A lost connection is never re-resolved.
#[cfg(feature = "postgres-tls")]
pub struct PinnedPostgres(postgres::Conn);

#[cfg(feature = "postgres-tls")]
impl PinnedPostgres {
    /// Connect to the checked address, using the configured host for TLS.
    pub async fn connect(mut config: Config, address: std::net::IpAddr) -> Result<Self> {
        config.tls = true;
        postgres::Conn::connect_at(&config, Some(address)).await.map(Self)
    }

    /// Run a query on the same connection.
    pub async fn query(&mut self, sql: &str) -> Result<Rows> {
        self.0.query(sql).await
    }
}

/// The driver a [`Connection`] runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Driver {
    /// PostgreSQL, over `tokio-postgres`.
    Postgres,
    /// MariaDB or MySQL, over `mysql_async`.
    Mysql,
    /// SQLite, over `rusqlite`.
    Sqlite,
}

impl Driver {
    fn dialect(self) -> Dialect {
        match self {
            Driver::Postgres => Dialect::Postgres,
            Driver::Mysql => Dialect::Mysql,
            Driver::Sqlite => Dialect::Sqlite,
        }
    }
}

/// Where and how to connect.
///
/// Build one per engine ([`Config::postgres`], [`Config::mysql`],
/// [`Config::sqlite`], [`Config::memory`]) or from a URL
/// ([`Config::from_url`]).
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    /// The driver.
    pub driver: Driver,
    /// The server's host (PostgreSQL, MariaDB, MySQL).
    pub host: String,
    /// The server's port: 5432 or 3306 when `None`.
    pub port: Option<u16>,
    /// The user (PostgreSQL defaults to `postgres`).
    pub user: Option<String>,
    /// The password.
    pub password: Option<String>,
    /// The database to open: PostgreSQL's database (the user's name when
    /// `None`), the MariaDB/MySQL schema selected (none when `None`), or the
    /// SQLite file (`:memory:` for an in-memory database).
    pub database: Option<String>,
    /// How long connecting may take, and SQLite's busy timeout. 3 seconds
    /// by default.
    pub timeout: Duration,
    /// The host name the adapter reports (`hostname()`, part of the cache
    /// keys of the documents it reads) when the server is reached at another
    /// address than its name (`host`): a container alias, a proxy.
    pub hostname: Option<String>,
    /// SQLite: whether fetched integers and reals read as strings
    /// (`PDO::ATTR_STRINGIFY_FETCHES`, which the adapters' connections set).
    /// Without it a value keeps its storage class, as a plain `PDO` reads it.
    /// `true` by default.
    pub stringify: bool,
    /// SQLite: whether the adapter can register its `REGEXP` function on the
    /// connection (PHP's `createFunction()`, which `Pdo\Sqlite` and Utopia's
    /// `PDO` have and a plain `PDO` does not). `true` by default.
    pub functions: bool,
    /// MariaDB/MySQL and PostgreSQL: whether the connection is encrypted with TLS, the server's
    /// certificate verified against the WebPKI roots for `host` (features `mariadb-tls` and
    /// `postgres-tls`; without them such a connection is refused). `false` by default.
    pub tls: bool,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("driver", &self.driver)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("database", &self.database)
            .field("timeout", &self.timeout)
            .field("hostname", &self.hostname)
            .field("stringify", &self.stringify)
            .field("functions", &self.functions)
            .field("tls", &self.tls)
            .finish_non_exhaustive()
    }
}

impl Config {
    fn new(driver: Driver, host: &str, port: Option<u16>) -> Self {
        Config {
            driver,
            host: host.to_owned(),
            port,
            user: None,
            password: None,
            database: None,
            timeout: Duration::from_secs(3),
            hostname: None,
            stringify: true,
            functions: true,
            tls: false,
        }
    }

    /// A PostgreSQL server.
    pub fn postgres(host: &str, port: u16) -> Self {
        Config::new(Driver::Postgres, host, Some(port))
    }

    /// A MariaDB or MySQL server.
    pub fn mysql(host: &str, port: u16) -> Self {
        Config::new(Driver::Mysql, host, Some(port))
    }

    /// A SQLite database file (created when missing).
    pub fn sqlite(path: &str) -> Self {
        Config::new(Driver::Sqlite, "", None).database(path)
    }

    /// An in-memory SQLite database.
    pub fn memory() -> Self {
        Config::sqlite(":memory:")
    }

    /// The user.
    #[must_use]
    pub fn user(mut self, user: &str) -> Self {
        self.user = Some(user.to_owned());
        self
    }

    /// The password.
    #[must_use]
    pub fn password(mut self, password: &str) -> Self {
        self.password = Some(password.to_owned());
        self
    }

    /// The database (see [`Config::database`](Config#structfield.database)).
    #[must_use]
    pub fn database(mut self, database: &str) -> Self {
        self.database = Some(database.to_owned());
        self
    }

    /// The host name to report (see [`Config::hostname`](Config#structfield.hostname)).
    #[must_use]
    pub fn hostname(mut self, hostname: &str) -> Self {
        self.hostname = Some(hostname.to_owned());
        self
    }

    /// The host name the adapter reports: [`Config::hostname`](Config#structfield.hostname),
    /// else the host (`''` for SQLite).
    pub fn reported_host(&self) -> &str {
        self.hostname.as_deref().unwrap_or(&self.host)
    }

    /// The server MariaDB/MySQL and PostgreSQL connect to: the host, `localhost` when it is empty.
    pub(crate) fn server(&self) -> &str {
        if self.host.is_empty() { "localhost" } else { &self.host }
    }

    /// Whether a MariaDB/MySQL or PostgreSQL connection uses TLS (see [`Config::tls`](Config#structfield.tls)).
    #[must_use]
    pub fn tls(mut self, tls: bool) -> Self {
        self.tls = tls;
        self
    }

    /// The connect (and SQLite busy) timeout.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// A configuration from a URL: `postgres://user@host:port/database` (or
    /// `postgresql://`; a password follows the user after a `:`),
    /// `mysql://...` (or `mariadb://`), `sqlite:///path/to/file` or
    /// `sqlite::memory:`. The user and password are percent-decoded.
    pub fn from_url(url: &str) -> Result<Self> {
        // The URL may hold a password: the error names only its scheme.
        let scheme = url.split_once(':').map_or("", |(s, _)| s).to_owned();
        let invalid = || Error::new(Kind::InvalidArgument, format!("Invalid {scheme} database URL"));
        if url == "sqlite::memory:" || url == "sqlite://:memory:" {
            return Ok(Config::memory());
        }
        let (scheme, rest) = url.split_once("://").ok_or_else(invalid)?;
        let driver = match scheme.to_ascii_lowercase().as_str() {
            "postgres" | "postgresql" | "pgsql" => Driver::Postgres,
            "mysql" | "mariadb" => Driver::Mysql,
            "sqlite" => return Ok(Config::sqlite(rest)),
            _ => return Err(invalid()),
        };
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let (credentials, address) = match authority.rsplit_once('@') {
            Some((c, a)) => (Some(c), a),
            None => (None, authority),
        };
        let (host, port) = match address.rsplit_once(':') {
            Some((h, p)) if !p.contains(']') => (h, Some(p.parse::<u16>().map_err(|_| invalid())?)),
            _ => (address, None),
        };
        let mut config = Config::new(driver, host.trim_start_matches('[').trim_end_matches(']'), port);
        if let Some(credentials) = credentials {
            let (user, password) = match credentials.split_once(':') {
                Some((u, p)) => (u, Some(p)),
                None => (credentials, None),
            };
            config.user = Some(percent_decode(user));
            config.password = password.map(percent_decode);
        }
        let database = path.split(['?', '#']).next().unwrap_or("");
        if !database.is_empty() {
            config.database = Some(percent_decode(database));
        }
        Ok(config)
    }
}

/// `%XX` escapes decoded (an invalid one is kept as written).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

/// What a value is bound to: a 1-based position (`?`) or a name (`:name`,
/// the leading `:` optional).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Param {
    /// The `n`th `?` placeholder, from 1.
    Position(usize),
    /// A named placeholder, stored with its leading `:`.
    Name(String),
}

impl From<usize> for Param {
    fn from(n: usize) -> Self {
        Param::Position(n)
    }
}

impl From<&str> for Param {
    fn from(name: &str) -> Self {
        Param::Name(if name.starts_with(':') { name.to_owned() } else { format!(":{name}") })
    }
}

impl From<String> for Param {
    fn from(name: String) -> Self {
        Param::from(name.as_str())
    }
}

impl From<&String> for Param {
    fn from(name: &String) -> Self {
        Param::from(name.as_str())
    }
}

/// What a statement returned.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows {
    /// The column names.
    pub columns: Vec<String>,
    /// One value per column, per row.
    pub rows: Vec<Vec<Value>>,
    /// The rows the statement changed, or the rows it returned.
    pub affected: u64,
    /// MariaDB/MySQL: the id an `AUTO_INCREMENT` insert generated (0 for
    /// none).
    pub last_insert_id: u64,
    /// The values keep their types instead of reading as strings (SQLite
    /// without [`Config::stringify`](Config#structfield.stringify)).
    pub native: bool,
}

/// The message a statement is refused with after a lost transaction.
pub const LOST_TRANSACTION: &str =
    "The transaction was lost with the connection: roll it back before running another statement";

/// A driver error: [`Kind::Driver`], `SQLSTATE[state]: description: code message`.
pub fn error(state: &str, code: Option<i64>, message: &str) -> Error {
    let text = match code {
        Some(code) => format!("SQLSTATE[{state}]: {}: {code} {message}", sqlstate::describe(state)),
        None => format!("SQLSTATE[{state}]: {}: {message}", sqlstate::describe(state)),
    };
    let mut e = Error::new(Kind::Driver, text).with_string_code(state.as_bytes());
    if let Some(code) = code {
        e = e.with_driver_code(code);
    }
    e
}

/// A failure to connect: `SQLSTATE[state] [code] message`, the code as
/// [`Error::code`].
pub(crate) fn connect_error(state: &str, code: i64, message: &str) -> Error {
    Error::new(Kind::Driver, format!("SQLSTATE[{state}] [{code}] {message}"))
        .with_string_code(state.as_bytes())
        .with_code(code)
        .with_driver_code(code)
}

/// A statement whose placeholders and values do not match (`HY093`).
pub(crate) fn invalid_parameter(supplement: &str) -> Error {
    error("HY093", None, supplement)
}

/// The error of a connection that is closed.
fn closed(driver: Driver) -> Error {
    match driver {
        Driver::Postgres => error("08006", None, "server closed the connection unexpectedly"),
        _ => error("HY000", Some(2006), "MySQL server has gone away"),
    }
}

/// One open connection of a driver.
enum Link {
    #[cfg(feature = "postgres")]
    Postgres(postgres::Conn),
    #[cfg(feature = "mariadb")]
    Mysql(mysql::Conn),
    #[cfg(feature = "sqlite")]
    Sqlite(sqlite::Conn),
    /// No connection: it was lost and reconnecting failed.
    Closed,
}

impl Link {
    async fn open(config: &Config) -> Result<Link> {
        match config.driver {
            #[cfg(feature = "postgres")]
            Driver::Postgres => Ok(Link::Postgres(postgres::Conn::connect(config).await?)),
            #[cfg(feature = "mariadb")]
            Driver::Mysql => Ok(Link::Mysql(mysql::Conn::connect(config).await?)),
            #[cfg(feature = "sqlite")]
            Driver::Sqlite => Ok(Link::Sqlite(sqlite::Conn::open(config)?)),
            #[allow(unreachable_patterns)]
            driver => Err(Error::new(Kind::Driver, format!("The {driver:?} driver is not built (enable its feature)"))),
        }
    }

    fn in_transaction(&self) -> bool {
        match self {
            #[cfg(feature = "postgres")]
            Link::Postgres(c) => c.in_transaction(),
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => c.in_transaction(),
            #[cfg(feature = "sqlite")]
            Link::Sqlite(c) => c.in_transaction(),
            Link::Closed => false,
        }
    }

    /// Why the connection was lost, as one fixed word.
    fn cause(&self) -> &str {
        match self {
            #[cfg(feature = "postgres")]
            Link::Postgres(c) => c.cause(),
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => c.cause(),
            #[cfg(feature = "sqlite")]
            Link::Sqlite(_) => "Other",
            Link::Closed => "ReconnectFailed",
        }
    }

    /// Whether the connection read a row large enough to renew it
    /// (MariaDB/MySQL).
    fn read_large_row(&self) -> bool {
        match self {
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => c.read_large_row(),
            _ => false,
        }
    }

    /// Whether a backslash is plain text in a quoted literal
    /// (`standard_conforming_strings` on PostgreSQL, `NO_BACKSLASH_ESCAPES`
    /// on MariaDB/MySQL; always on SQLite).
    fn standard_strings(&self) -> bool {
        match self {
            #[cfg(feature = "postgres")]
            Link::Postgres(c) => c.standard_strings(),
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => c.no_backslash_escapes(),
            _ => true,
        }
    }

    /// Runs a statement as [`placeholders::bind`] wrote it: UTF-8 but on
    /// MariaDB/MySQL, whose literals carry a value's bytes as they are.
    async fn query(&mut self, driver: Driver, sql: &[u8], values: Vec<Value>) -> Result<Rows> {
        let _ = (sql, &values);
        match self {
            #[cfg(feature = "postgres")]
            Link::Postgres(c) => c.query(utf8(sql)?).await,
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => c.query(sql).await,
            #[cfg(feature = "sqlite")]
            Link::Sqlite(c) => c.query(utf8(sql)?, values),
            Link::Closed => Err(closed(driver)),
        }
    }

    /// SQLite: compiles a statement without running it, failing as running
    /// it would. The other engines' statements are only sent when they run.
    fn compile(&self, sql: &str) -> Result<()> {
        let _ = sql;
        match self {
            #[cfg(feature = "sqlite")]
            Link::Sqlite(c) => c.compile(sql),
            _ => Ok(()),
        }
    }

    async fn batch(&mut self, driver: Driver, sql: &str) -> Result<u64> {
        let _ = sql;
        match self {
            #[cfg(feature = "postgres")]
            Link::Postgres(c) => c.batch(sql).await,
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => c.batch(sql).await,
            #[cfg(feature = "sqlite")]
            Link::Sqlite(c) => c.batch(sql),
            Link::Closed => Err(closed(driver)),
        }
    }

    async fn close(self) {
        match self {
            #[cfg(feature = "postgres")]
            Link::Postgres(c) => c.close().await,
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => c.close().await,
            #[cfg(feature = "sqlite")]
            Link::Sqlite(_) => {}
            Link::Closed => {}
        }
    }
}

/// A statement [`placeholders::bind`] wrote for PostgreSQL or SQLite, which
/// is UTF-8: its SQL is, and so are the literals it writes in.
#[cfg_attr(not(any(feature = "postgres", feature = "sqlite")), allow(dead_code))]
fn utf8(sql: &[u8]) -> Result<&str> {
    std::str::from_utf8(sql).map_err(|_| invalid_parameter("statement is not UTF-8"))
}

/// A transaction control statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Begin,
    Commit,
    Rollback,
}

/// One connection, with lost-connection recovery (see the [module
/// docs](self)).
pub struct Connection {
    config: Config,
    link: Link,
    /// Session statements replayed on every new connection, by setting.
    session: Vec<(String, String)>,
    /// The error that lost an open transaction, until the caller rolls back.
    lost: Option<Error>,
    /// SQLite: whether `REGEXP` is registered (and is again on reconnect).
    #[cfg_attr(not(feature = "sqlite"), allow(dead_code))]
    regexp: bool,
    /// A connection opening to take over from this one after it read a
    /// large row ([`Connection::renew`]).
    renewal: Option<Renewal>,
    /// The earliest the connection is renewed again.
    renewable_at: Instant,
    /// When the last statement ended ([`Using`]), or the connection was opened.
    used_at: Instant,
}

/// How often a connection is renewed at most.
const RENEWAL_INTERVAL: Duration = Duration::from_secs(60);

/// A statement running on a connection. Dropped when it ends, also because its caller stopped
/// waiting, it notes the time ([`Connection::used_at`]).
struct Using<'a>(&'a mut Instant);

impl Drop for Using<'_> {
    fn drop(&mut self) {
        *self.0 = Instant::now();
    }
}

/// A connection opening in the background, with the session it replays.
struct Renewal {
    session: Vec<(String, String)>,
    link: utopia_async::JoinHandle<Result<Link>>,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connection").field("config", &self.config).finish_non_exhaustive()
    }
}

impl Connection {
    /// Connects.
    ///
    /// Fails with a [`Kind::Driver`] error: `SQLSTATE[08006] [7] ...` when
    /// PostgreSQL refuses, `SQLSTATE[HY000] [2002] ...` (or the server's
    /// error, such as `[1045] Access denied ...`) when MariaDB/MySQL does,
    /// `SQLSTATE[HY000] [14] unable to open database file` when SQLite
    /// cannot open the file.
    pub async fn connect(config: Config) -> Result<Connection> {
        let link = Link::open(&config).await?;
        Ok(Connection {
            config,
            link,
            session: Vec::new(),
            lost: None,
            regexp: false,
            renewal: None,
            renewable_at: Instant::now(),
            used_at: Instant::now(),
        })
    }

    /// The driver.
    pub fn driver(&self) -> Driver {
        self.config.driver
    }

    /// The configuration it connects with.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Whether a transaction is open: one the engine holds (a raw `BEGIN`
    /// counts), or one lost with the connection and not rolled back yet.
    pub fn in_transaction(&self) -> bool {
        self.lost.is_some() || self.link.in_transaction()
    }

    /// Whether the open transaction was lost with the connection and not rolled back yet:
    /// every statement but a `ROLLBACK` is refused without being sent.
    pub fn lost_transaction(&self) -> bool {
        self.lost.is_some()
    }

    /// Runs one statement with its bound values and returns its rows.
    ///
    /// SQLite prepares the statement with the values bound natively;
    /// PostgreSQL and MariaDB/MySQL get them written in as literals, as
    /// `pdo_pgsql` and `pdo_mysql` do (on PostgreSQL a value that is not
    /// UTF-8 leaves the statement unrun and returns no rows, as `pdo_pgsql`
    /// does). MariaDB/MySQL run it over the text protocol, so it may hold
    /// several queries: the first one's rows are returned and a later one's
    /// failure fails the call.
    pub async fn query(&mut self, sql: &str, params: &[(Param, Value)]) -> Result<Rows> {
        self.renew();
        let rows = self.run(sql, params).await;
        self.plan_renewal();
        rows
    }

    async fn run(&mut self, sql: &str, params: &[(Param, Value)]) -> Result<Rows> {
        self.guard(sql)?;
        let driver = self.config.driver;
        let standard = self.link.standard_strings();
        let bound = phase::timed(phase::SQL_BIND, || placeholders::bind(sql, driver.dialect(), params, standard))?;
        let Some((text, values)) = bound else { return Ok(Rows::default()) };
        let started = Instant::now();
        let idle = started.saturating_duration_since(self.used_at);
        let using = Using(&mut self.used_at);
        let rows = self.link.query(driver, &text, values).await;
        drop(using);
        phase::record(phase::SQL_QUERY, started.elapsed());
        match rows {
            Err(e) if crate::connection::is_lost(&e) => {
                if crate::database::readback::WRITER_READBACK.try_with(|_| ()).is_ok() {
                    return Err(e);
                }
                let in_transaction = self.link.in_transaction();
                let recovered = self.recover(&e, idle).await;
                if in_transaction {
                    // After the recovery, which ends an earlier refusal, and also when it failed.
                    self.lost = Some(e.clone());
                    return recovered.and(Err(e));
                }
                recovered?;
                let bound = placeholders::bind(sql, driver.dialect(), params, self.link.standard_strings())?;
                let Some((text, values)) = bound else { return Ok(Rows::default()) };
                let _using = Using(&mut self.used_at);
                self.link.query(driver, &text, values).await
            }
            other => other,
        }
    }

    /// SQLite: compiles `sql` without running it, failing as running it
    /// would (`pdo_sqlite` prepares natively, so a statement that does not
    /// compile fails before its values are bound). Nothing on the other
    /// engines, whose emulated prepares send nothing until they run.
    pub fn compile(&self, sql: &str) -> Result<()> {
        self.link.compile(sql)
    }

    /// Runs statements without parameters (several separated by `;`) and
    /// returns the rows the last one changed.
    pub async fn batch(&mut self, sql: &str) -> Result<u64> {
        self.renew();
        let changed = self.run_batch(sql).await;
        self.plan_renewal();
        changed
    }

    async fn run_batch(&mut self, sql: &str) -> Result<u64> {
        self.guard(sql)?;
        let driver = self.config.driver;
        let idle = self.used_at.elapsed();
        let using = Using(&mut self.used_at);
        let changed = self.link.batch(driver, sql).await;
        drop(using);
        match changed {
            Err(e) if crate::connection::is_lost(&e) => {
                let in_transaction = self.link.in_transaction();
                let recovered = self.recover(&e, idle).await;
                if in_transaction {
                    // After the recovery, which ends an earlier refusal, and also when it failed.
                    self.lost = Some(e.clone());
                    return recovered.and(Err(e));
                }
                recovered?;
                let _using = Using(&mut self.used_at);
                self.link.batch(driver, sql).await
            }
            other => other,
        }
    }

    /// Starts a transaction; fails with `There is already an active
    /// transaction` while the engine holds one.
    pub async fn begin(&mut self) -> Result<()> {
        self.control(Control::Begin).await
    }

    /// Commits; fails with `There is no active transaction` when the engine
    /// holds none.
    pub async fn commit(&mut self) -> Result<()> {
        self.control(Control::Commit).await
    }

    /// Rolls back; fails with `There is no active transaction` when the
    /// engine holds none. After a lost transaction it only ends the refusal.
    pub async fn rollback(&mut self) -> Result<()> {
        self.control(Control::Rollback).await
    }

    async fn control(&mut self, op: Control) -> Result<()> {
        if op == Control::Rollback && self.lost.take().is_some() {
            return Ok(());
        }
        self.renew();
        let (sql, active) = match op {
            Control::Begin => ("BEGIN", true),
            Control::Commit => ("COMMIT", false),
            Control::Rollback => ("ROLLBACK", false),
        };
        self.guard(sql)?;
        let holds = self.link.in_transaction();
        if holds == active {
            let message =
                if active { "There is already an active transaction" } else { "There is no active transaction" };
            return Err(Error::new(Kind::Driver, message).with_code(0));
        }
        let sql = match (op, self.config.driver) {
            (Control::Begin, Driver::Mysql) => "START TRANSACTION",
            _ => sql,
        };
        let driver = self.config.driver;
        let idle = self.used_at.elapsed();
        let using = Using(&mut self.used_at);
        let changed = self.link.batch(driver, sql).await;
        drop(using);
        match changed {
            Ok(_) => Ok(()),
            Err(e) if crate::connection::is_lost(&e) => {
                let in_transaction = self.link.in_transaction();
                let recovered = self.recover(&e, idle).await;
                if op == Control::Begin && !in_transaction {
                    recovered?;
                    let _using = Using(&mut self.used_at);
                    return self.link.batch(driver, sql).await.map(|_| ());
                }
                if op != Control::Rollback {
                    self.lost = Some(e.clone());
                }
                recovered.and(Err(e))
            }
            Err(e) => Err(e),
        }
    }

    /// The id the last insert generated: PostgreSQL's `LASTVAL()`, the
    /// `AUTO_INCREMENT` id of the last MariaDB/MySQL statement, SQLite's last
    /// row id.
    pub async fn last_insert_id(&mut self) -> Result<Value> {
        match &mut self.link {
            #[cfg(feature = "postgres")]
            Link::Postgres(c) => c.last_insert_id().await,
            #[cfg(feature = "mariadb")]
            Link::Mysql(c) => Ok(Value::Int(c.last_insert_id() as i64)),
            #[cfg(feature = "sqlite")]
            Link::Sqlite(c) => Ok(Value::Int(c.last_insert_id())),
            Link::Closed => Err(closed(self.config.driver)),
        }
    }

    /// Runs a statement that sets session state and replays it on every
    /// connection a reconnect opens; a later statement for the same
    /// `setting` replaces the earlier one. A statement that fails is not
    /// kept.
    pub async fn configure(&mut self, setting: &str, statement: &str) -> Result<()> {
        self.batch(statement).await?;
        match self.session.iter_mut().find(|(s, _)| s == setting) {
            Some(slot) => slot.1 = statement.to_owned(),
            None => self.session.push((setting.to_owned(), statement.to_owned())),
        }
        Ok(())
    }

    /// Opens a new connection, replays the configured session on it (and
    /// SQLite's `REGEXP`), then replaces the current one and ends a lost
    /// transaction's refusal. When a replayed statement fails, the current
    /// connection stays and the error is returned.
    pub async fn reconnect(&mut self) -> Result<()> {
        let mut link = Link::open(&self.config).await?;
        for (_, statement) in &self.session {
            if let Err(e) = link.batch(self.config.driver, statement).await {
                link.close().await;
                return Err(e);
            }
        }
        #[cfg(feature = "sqlite")]
        if self.regexp
            && let Link::Sqlite(c) = &link
        {
            c.register_regexp();
        }
        let old = std::mem::replace(&mut self.link, link);
        old.close().await;
        self.lost = None;
        self.used_at = Instant::now();
        Ok(())
    }

    /// After a statement, once the connection read a large row: opens a
    /// connection in the background, which replays the session, for
    /// [`Connection::renew`] to switch to. At most once per
    /// [`RENEWAL_INTERVAL`].
    fn plan_renewal(&mut self) {
        if self.renewal.is_some() || !self.link.read_large_row() || Instant::now() < self.renewable_at {
            return;
        }
        let (config, session) = (self.config.clone(), self.session.clone());
        let replayed = session.clone();
        let link = utopia_async::spawn(async move {
            let mut link = Link::open(&config).await?;
            for (_, statement) in &replayed {
                if let Err(e) = link.batch(config.driver, statement).await {
                    link.close().await;
                    return Err(e);
                }
            }
            Ok(link)
        });
        self.renewal = Some(Renewal { session, link });
        self.renewable_at = Instant::now() + RENEWAL_INTERVAL;
    }

    /// Before a statement: switches to the connection
    /// [`Connection::plan_renewal`] opened once it is open, outside a
    /// transaction and with the session unchanged, and closes the old one
    /// in the background. A renewal that failed is dropped.
    fn renew(&mut self) {
        let ready = self.renewal.as_ref().is_some_and(|renewal| renewal.link.is_finished());
        if !ready || self.in_transaction() {
            return;
        }
        let Some(renewal) = self.renewal.take() else { return };
        let Some(Ok(Ok(link))) = renewal.link.now_or_never() else { return };
        let old = if renewal.session == self.session { std::mem::replace(&mut self.link, link) } else { link };
        utopia_async::spawn(old.close());
    }

    /// Reconnects after `e` lost the connection, logging it with its cause, the server and how
    /// long the connection was unused before the statement.
    async fn recover(&mut self, e: &Error, idle: Duration) -> Result<()> {
        tracing::warn!("[Database] {}", e.message());
        tracing::warn!(
            "[Database] Lost connection detected. Reconnecting... (cause: {}, host: {}, idle: {:.0}s)",
            self.link.cause(),
            self.config.server(),
            idle.as_secs_f64(),
        );
        if let Err(reconnect) = self.reconnect().await {
            let old = std::mem::replace(&mut self.link, Link::Closed);
            old.close().await;
            return Err(reconnect);
        }
        Ok(())
    }

    /// SQLite: registers the `REGEXP` function SQLite's `REGEXP` operator
    /// calls (PHP's `preg_match` with the pattern between `\x01` delimiters
    /// and the `u` modifier; a `null` operand, a pattern longer than 512
    /// bytes or one that fails never matches; one that does not compile
    /// fails the statement as an invalid query), again on every reconnect.
    /// Returns whether it was registered (`false` on other engines, and
    /// without [`Config::functions`](Config#structfield.functions)).
    pub fn register_regexp(&mut self) -> bool {
        match &self.link {
            #[cfg(feature = "sqlite")]
            Link::Sqlite(c) if self.config.functions => {
                self.regexp = c.register_regexp();
                self.regexp
            }
            _ => false,
        }
    }

    /// Refuses a statement while a lost transaction is not rolled back; a
    /// bare `ROLLBACK` ends the refusal and passes.
    fn guard(&mut self, statement: &str) -> Result<()> {
        let Some(lost) = &self.lost else { return Ok(()) };
        if statement.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']).eq_ignore_ascii_case("ROLLBACK") {
            self.lost = None;
            return Ok(());
        }
        Err(Error::new(Kind::Driver, LOST_TRANSACTION).with_code(0).with_previous(lost.clone()))
    }
}

/// The first two keywords of a statement, after comments and whitespace,
/// upper-cased (PostgreSQL's transaction tracking).
#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
fn keywords(sql: &str) -> (String, String) {
    let b = sql.as_bytes();
    let mut i = 0;
    let mut words = Vec::with_capacity(2);
    while words.len() < 2 {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b';') {
            i += 1;
        }
        if b[i..].starts_with(b"--") {
            i = b[i..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| i + n);
            continue;
        }
        if b[i..].starts_with(b"/*") {
            i = b[i + 2..].windows(2).position(|w| w == b"*/").map_or(b.len(), |n| i + 2 + n + 2);
            continue;
        }
        let word = b[i..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
        words.push(sql[i..i + word].to_ascii_uppercase());
        if word == 0 {
            break;
        }
        i += word;
    }
    words.resize(2, String::new());
    let second = words.pop().unwrap_or_default();
    (words.pop().unwrap_or_default(), second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_name_the_server() {
        let config = Config::from_url("postgres://root@db:5433/app").unwrap();
        assert_eq!(config.driver, Driver::Postgres);
        assert_eq!(config.host, "db");
        assert_eq!(config.port, Some(5433));
        assert_eq!(config.user.as_deref(), Some("root"));
        assert_eq!(config.password, None);
        assert_eq!(config.database.as_deref(), Some("app"));

        let config = Config::from_url("mariadb://localhost").unwrap();
        assert_eq!(config.driver, Driver::Mysql);
        assert_eq!(config.port, None);
        assert_eq!(config.user, None);
        assert_eq!(config.database, None);

        assert_eq!(Config::from_url("sqlite::memory:").unwrap(), Config::memory());
        assert_eq!(Config::from_url("sqlite:///tmp/a.db").unwrap(), Config::sqlite("/tmp/a.db"));
        assert!(Config::from_url("redis://localhost").is_err());
        let error = Config::from_url("mysql://root:pw@db:port/app").unwrap_err();
        assert_eq!(error.message(), "Invalid mysql database URL");
    }

    #[test]
    fn credentials_are_percent_decoded() {
        assert_eq!(percent_decode("p%40ss%2"), "p@ss%2");
        assert_eq!(percent_decode("%zz"), "%zz");
    }

    #[test]
    fn keywords_skip_comments() {
        assert_eq!(keywords("/* a: b */\n  begin;"), ("BEGIN".into(), String::new()));
        assert_eq!(keywords("-- x\nrollback /* y */ to x"), ("ROLLBACK".into(), "TO".into()));
        assert_eq!(keywords(""), (String::new(), String::new()));
    }

    #[test]
    fn driver_errors_carry_the_state_and_code() {
        let e = error("23000", Some(1062), "Duplicate entry 'a' for key 'b'");
        assert_eq!(e.kind(), Kind::Driver);
        assert_eq!(e.state(), Some("23000"));
        assert_eq!(e.driver_code(), Some(1062));
        assert_eq!(
            e.message(),
            "SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'a' for key 'b'"
        );
    }
}
