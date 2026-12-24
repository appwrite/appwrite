//! Whether an error means the connection to the database was lost.
//!
//! PHP: `Utopia\Database\Connection`.

/// MySQL and MariaDB error codes of a lost connection (`ER_SERVER_SHUTDOWN`,
/// `CR_CONNECTION_ERROR`, `CR_SERVER_GONE_ERROR`, `CR_SERVER_LOST`,
/// `ER_CLIENT_INTERACTION_TIMEOUT`).
///
/// PHP: `Connection::MYSQL_ERRORS`.
pub const MYSQL_ERRORS: [i64; 5] = [1053, 2002, 2006, 2013, 4031];

/// PostgreSQL SQLSTATEs of a lost connection (`admin_shutdown`,
/// `crash_shutdown`, `cannot_connect_now`, `database_dropped`,
/// `idle_session_timeout`).
///
/// PHP: `Connection::POSTGRES_STATES`.
pub const POSTGRES_STATES: [&str; 5] = ["57P01", "57P02", "57P03", "57P04", "57P05"];

/// The SQLSTATE class of connection exceptions.
///
/// PHP: `Connection::CONNECTION_EXCEPTION_CLASS`.
pub const CONNECTION_EXCEPTION_CLASS: &str = "08";

/// Messages of errors caused by a lost connection, as Swoole lists them
/// (`Swoole\Database\DetectsLostConnections::ERROR_MESSAGES`, in the Swoole
/// library bundled with the dev image's extension), checked first.
pub const SWOOLE_LOST_CONNECTION_MESSAGES: &[&str] = &[
    "server has gone away",
    "Server has gone away",
    "SSL operation failed with code 5",
    "timed out",
    "Error reading result",
];

/// The library's own lost-connection messages.
///
/// PHP: `Connection::$errors`.
pub const LOST_CONNECTION_MESSAGES: &[&str] = &[
    "server has gone away",
    "Server has gone away",
    "no connection to the server",
    "Lost connection",
    "is dead or not enabled",
    "Error while sending",
    "decryption failed or bad record mac",
    "server closed the connection unexpectedly",
    "SSL connection has been closed unexpectedly",
    "Error writing data to the connection",
    "Resource deadlock avoided",
    "Transaction() on null",
    "child connection forced to terminate due to client_idle_limit",
    "query_wait_timeout",
    "reset by peer",
    "Physical connection is not usable",
    "TCP Provider: Error code 0x68",
    "ORA-03113",
    "ORA-03114",
    "Packets out of order. Expected",
    "Adaptive Server connection failed",
    "Communication link failure",
    "connection is no longer usable",
    "Login timeout expired",
    "SQLSTATE[HY000] [2002] Connection refused",
    "running with the --read-only option so it cannot execute this statement",
    "The connection is broken and recovery is not possible. The connection is marked by the client driver as unrecoverable. No attempt was made to restore the connection.",
    "SQLSTATE[HY000] [2002] php_network_getaddresses: getaddrinfo failed: Try again",
    "SQLSTATE[HY000] [2002] php_network_getaddresses: getaddrinfo failed: Name or service not known",
    "SQLSTATE[HY000] [2002] php_network_getaddresses: getaddrinfo for",
    "SQLSTATE[HY000]: General error: 7 SSL SYSCALL error: EOF detected",
    "SSL error: unexpected eof",
    "SQLSTATE[HY000] [2002] Connection timed out",
    "SSL: Connection timed out",
    "SQLSTATE[HY000]: General error: 1105 The last transaction was aborted due to Seamless Scaling. Please retry.",
    "Temporary failure in name resolution",
    "SQLSTATE[08S01]: Communication link failure",
    "SQLSTATE[08006] [7] could not connect to server: Connection refused Is the server running on host",
    "SQLSTATE[HY000]: General error: 7 SSL SYSCALL error: No route to host",
    "The client was disconnected by the server because of inactivity. See wait_timeout and interactive_timeout for configuring this behavior.",
    "SQLSTATE[08006] [7] could not translate host name",
    "TCP Provider: Error code 0x274C",
    "SQLSTATE[HY000] [2002] No such file or directory",
    "SSL: Operation timed out",
    "Reason: Server is in script upgrade mode. Only administrator can connect at this time.",
    "Unknown $curl_error_code: 77",
    "SSL: Handshake timed out",
    "SQLSTATE[08006] [7] SSL error: sslv3 alert unexpected message",
    "SQLSTATE[08006] [7] unrecognized SSL error code:",
    "SQLSTATE[HY000] [1045] Access denied for user",
    "SQLSTATE[HY000] [2002] No connection could be made because the target machine actively refused it",
    "SQLSTATE[HY000] [2002] A connection attempt failed because the connected party did not properly respond after a period of time, or established connection failed because connected host has failed to respond",
    "SQLSTATE[HY000] [2002] Network is unreachable",
    "SQLSTATE[HY000] [2002] The requested address is not valid in its context",
    "SQLSTATE[HY000] [2002] A socket operation was attempted to an unreachable network",
    "SQLSTATE[HY000] [2002] Operation now in progress",
    "SQLSTATE[HY000] [2002] Operation in progress",
    "SQLSTATE[HY000]: General error: 3989",
    "went away",
    "No such file or directory",
    "server is shutting down",
    "failed to connect to",
    "Channel connection is closed",
    "Connection lost",
    "Broken pipe",
    "SQLSTATE[25006]: Read only sql transaction: 7",
    "vtgate connection error: no healthy endpoints",
    "primary is not serving, there may be a reparent operation in progress",
    "current keyspace is being resharded",
    "no healthy tablet available",
    "transaction pool connection limit exceeded",
    "SSL operation failed with code 5",
    "timed out",
    "Error reading result",
    "Max connect timeout reached",
];

/// Whether an error with `message` was caused by a lost connection: the
/// message contains one of [`SWOOLE_LOST_CONNECTION_MESSAGES`] or
/// [`LOST_CONNECTION_MESSAGES`] (case-sensitively, bytes as they are).
///
/// ```
/// use utopia_database::connection::has_error;
///
/// assert!(has_error("SQLSTATE[08006] [7] server closed the connection unexpectedly"));
/// assert!(has_error("Max connect timeout reached"));
/// assert!(!has_error("SQLSTATE[23505]: Unique violation"));
/// ```
///
/// PHP: `Connection::hasError($e)` on `$e->getMessage()`
/// (`DetectsLostConnections::causedByLostConnection($e)`, then `mb_strpos`
/// over `Connection::$errors`; every needle is ASCII, so a byte search
/// finds what `mb_strpos` finds, invalid UTF-8 around it included).
pub fn has_error(message: impl AsRef<[u8]>) -> bool {
    let message = message.as_ref();
    SWOOLE_LOST_CONNECTION_MESSAGES
        .iter()
        .chain(LOST_CONNECTION_MESSAGES)
        .any(|needle| php_std::string::str_contains(message, needle.as_bytes()))
}

/// Whether a driver error's SQLSTATE (`errorInfo[0]`) or driver code
/// (`errorInfo[1]`) means a lost connection: a state of the connection
/// exception class `08`, one of [`POSTGRES_STATES`], or one of
/// [`MYSQL_ERRORS`].
///
/// ```
/// use utopia_database::connection::has_lost_connection_code;
///
/// assert!(has_lost_connection_code(Some("08006"), None));
/// assert!(has_lost_connection_code(Some("57P01"), None));
/// assert!(has_lost_connection_code(Some("HY000"), Some(2006)));
/// assert!(!has_lost_connection_code(Some("23000"), Some(1062)));
/// ```
///
/// PHP: `Connection::hasLostConnectionCode()`, for a `PDOException`.
pub fn has_lost_connection_code(state: Option<&str>, driver_code: Option<i64>) -> bool {
    if state.is_some_and(|s| s.starts_with(CONNECTION_EXCEPTION_CLASS)) {
        return true;
    }
    state.is_some_and(|s| POSTGRES_STATES.contains(&s)) || driver_code.is_some_and(|c| MYSQL_ERRORS.contains(&c))
}

/// MySQL and MariaDB error codes of a connection that was refused or closed
/// (`ER_CON_COUNT_ERROR`, `ER_SERVER_SHUTDOWN`, `CR_CONNECTION_ERROR`,
/// `CR_CONN_HOST_ERROR`), and the two a proxy in front of the server reports
/// while it finds no server to hand the session to (`9001`, `9002`).
pub const CONNECT_ERRORS: [i64; 6] = [1040, 1053, 2002, 2003, 9001, 9002];

/// PostgreSQL SQLSTATEs of a connection that was refused or closed
/// (`sqlclient_unable_to_establish_sqlconnection`, `connection_does_not_exist`,
/// `sqlserver_rejected_establishment_of_sqlconnection`, `connection_failure`, which the
/// driver also reports for a connection it could not open or found closed,
/// `too_many_connections`, `cannot_connect_now`).
pub const CONNECT_STATES: [&str; 6] = ["08001", "08003", "08004", "08006", "53300", "57P03"];

/// Whether `error`, or an error it wraps, is a driver error
/// ([`crate::Kind::Driver`]) of a connection that was refused or closed
/// ([`CONNECT_ERRORS`], [`CONNECT_STATES`]). Some of these can also end a
/// statement that was already sent, so this alone does not say that nothing
/// was stored. Another kind's code of the same number does not count, and
/// neither does an error that already says what happened to a commit
/// ([`crate::Kind::Unconfirmed`]), on any level.
///
/// ```
/// use utopia_database::connection::is_unreachable;
/// use utopia_database::{Error, Kind};
///
/// let refused = || {
///     Error::new(Kind::Driver, "SQLSTATE[HY000]: General error: 9001 Max connect timeout reached")
///         .with_string_code(b"HY000")
///         .with_driver_code(9001)
/// };
/// assert!(is_unreachable(&refused()));
/// let duplicate = Error::new(Kind::Driver, "SQLSTATE[23000]: 1062 Duplicate entry")
///     .with_string_code(b"23000")
///     .with_driver_code(1062);
/// assert!(!is_unreachable(&duplicate));
/// assert!(!is_unreachable(&Error::new(Kind::Mongo, "socket error").with_code(9001)));
/// let unconfirmed = Error::new(Kind::Unconfirmed, "Failed to commit").with_previous(refused());
/// assert!(!is_unreachable(&unconfirmed));
/// let closed = || Error::new(Kind::Driver, "server closed the connection unexpectedly").with_string_code(b"08006");
/// assert!(is_unreachable(&closed()));
/// assert!(!is_unreachable(&Error::new(Kind::Unconfirmed, "Failed to commit").with_previous(closed())));
/// ```
pub fn is_unreachable(error: &crate::Error) -> bool {
    let chain = || std::iter::successors(Some(error), |error| error.previous());
    if chain().any(|error| error.is_a(crate::Kind::Unconfirmed)) {
        return false;
    }
    chain().any(|error| {
        error.kind() == crate::Kind::Driver
            && (error.driver_code().is_some_and(|code| CONNECT_ERRORS.contains(&code))
                || error.state().is_some_and(|state| CONNECT_STATES.contains(&state)))
    })
}

/// Whether `error` was caused by a lost connection:
/// a driver error ([`crate::Kind::Driver`]) whose state ([`crate::Error::state`],
/// `errorInfo[0]`) or driver code ([`crate::Error::driver_code`],
/// `errorInfo[1]`) means one, or any error whose message does
/// ([`has_error`]).
///
/// PHP: `Connection::hasError($e)`.
pub fn is_lost(error: &crate::Error) -> bool {
    if error.kind() == crate::Kind::Driver && has_lost_connection_code(error.state(), error.driver_code()) {
        return true;
    }
    has_error(error.message_bytes())
}
