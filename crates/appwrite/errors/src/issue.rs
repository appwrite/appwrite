//! The workflow states of an issue (`errorIssues`), set by the routes and followed by
//! `worker-errors`.

pub const UNRESOLVED: &str = "unresolved";
/// Reopens as `regressed` on an event of a release at or after `resolvedInRelease`, or of any
/// release when that is empty.
pub const RESOLVED: &str = "resolved";
/// Reopens once `ignoreUntil` passes or the issue's `count` reaches `ignoreCount`.
pub const IGNORED: &str = "ignored";
/// Never reopens; its events are still counted.
pub const MUTED: &str = "muted";

pub const STATUSES: &[&str] = &[UNRESOLVED, RESOLVED, IGNORED, MUTED];

/// A release's `ordinal` is when it was released, in Unix seconds: `resolvedInRelease` and an
/// event's release are compared by it.
pub const RELEASE_ORDINAL: &str = "ordinal";
