//! A scheduler that reconciles schedules from a source of truth and
//! dispatches cron, interval, delayed and fixed-time occurrences without
//! silently skipping a run.
//!
//! A [`Scheduler`] keeps the schedules a [`Source`] lists (usually database
//! rows) in memory, each built into a [`Trigger`]: a [`Cron`] expression, an
//! [`Interval`], a one-shot [`At`], or any of them [`Shifted`] by an offset.
//! Every tick selects the occurrences in a half-open window that opens where
//! the previous committed window closed, so nothing falls between ticks, and
//! commits that watermark to a [`Store`] together with a leadership lease, so
//! replicas sharing a [`RedisStore`] elect one dispatcher and a successor
//! resumes where its predecessor stopped. Time comes from a [`Clock`]: the
//! wall clock, or a [`TestClock`] that stands still until advanced.
//!
//! Moments are [`time::OffsetDateTime`]s and spans [`std::time::Duration`]s; the loop runs on
//! tokio. The scheduler keeps moments to the microsecond.
//!
//! # PHP
//!
//! This crate replaces `utopia-php/schedule`.
//!
//! The design is that library's, and the two share what leaves the process: the claim record a
//! [`RedisStore`] keeps and the identity [`Occurrence::key`] derives, so schedulers of both kinds
//! can stand by for one another during a migration. The API is Rust's own.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod clock;
mod error;
mod moment;
mod occurrence;
mod scheduler;
mod source;
mod store;
mod trigger;

pub use clock::{Clock, SystemClock, TestClock};
pub use error::{BoxError, Error};
pub use occurrence::Occurrence;
pub use scheduler::{Options, Scheduler};
pub use source::{Entry, Made, Row, Source};
pub use store::{Claim, MemoryStore, RedisConfig, RedisStore, Store};
pub use trigger::{At, Cron, Interval, Shifted, Trigger};

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

/// The lifecycle guide (`lifecycle.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../lifecycle.md")]
pub struct Lifecycle;
