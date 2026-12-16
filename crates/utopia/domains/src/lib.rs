//! Domain names against the Public Suffix List.
//!
//! [`Domain`] lower-cases a name and splits it at its public suffix: in
//! `blog.example.co.uk`, the suffix is `co.uk`, the registrable domain
//! `example.co.uk` and the subdomain `blog`. It also tells whether the
//! matching rule is on the list, whether it is in the ICANN or the private
//! section ([`Section`]), and whether the TLD is reserved for testing
//! (`test`, `localhost`).
//!
//! The Public Suffix List is embedded in the crate
//! (`data/public-suffix-list.txt`) and parsed once, on first use, unless a
//! list is installed with [`PublicSuffixList::install`].
//! [`Domain::with_list`] parses against another list.
//!
//! Enable `validators` for public and registrable domain checks, or `registrar`
//! for registration operations and an in-memory registrar.
//!
//! # PHP
//!
//! This crate replaces `utopia-php/domains`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Domains\Domain` | [`Domain`] |
//! | `new Domain($domain)` | [`Domain::new`] (the global list) or [`Domain::with_list`] |
//! | `get()`, `getApex()`, `getTLD()`, `getSuffix()`, `getRule()` | [`Domain::get`], [`Domain::apex`], [`Domain::tld`], [`Domain::suffix`], [`Domain::rule`] |
//! | `getRegisterable()`, `getName()`, `getSub()` | [`Domain::registerable`], [`Domain::name`], [`Domain::sub`] |
//! | `isKnown()`, `isICANN()`, `isPrivate()`, `isTest()` | [`Domain::is_known`], [`Domain::is_icann`], [`Domain::is_private`], [`Domain::is_test`] |
//! | `data/data.php` (the list `Domain` includes) | [`PublicSuffixList`] ([`PublicSuffixList::EMBEDDED`]) |
//!
//! The embedded list, `data/public-suffix-list.txt`, is exported from the PHP
//! package's `data/data.php` by `data/export.php`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod domain;
mod error;

pub use domain::{Domain, PublicSuffixList, Section};
pub use error::Error;

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

#[cfg(feature = "registrar")]
pub mod registrar;
#[cfg(feature = "validators")]
pub mod validator;
