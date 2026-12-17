//! Choosing between endpoints: keep a list of options (workers, regions,
//! upstream servers), filter out the ones that cannot serve right now, and let
//! an algorithm choose one of the rest.
//!
//! A [`Balancer`] holds options of any type, [filters](Balancer::add_filter)
//! and an [`Algorithm`]: [`First`], [`Last`], [`Random`] or [`RoundRobin`], or
//! your own. Each [`Random`] owns its generator: [`Random::seeded`] makes the
//! same picks for the same seed, and [`Random::with_source`] draws from any
//! [`Source`].
//!
//! ```
//! use utopia_balancer::{Balancer, First};
//!
//! struct Region {
//!     dc: &'static str,
//!     cpu: u8,
//! }
//!
//! let mut balancer = Balancer::new(First);
//! balancer
//!     .add_option(Region { dc: "fra-1", cpu: 91 })
//!     .add_option(Region { dc: "lon-1", cpu: 35 })
//!     .add_filter(|r| r.cpu < 50);
//!
//! assert_eq!(balancer.run()?.map(|r| r.dc), Some("lon-1"));
//! # Ok::<(), utopia_balancer::Error>(())
//! ```
//!
//! ```php
//! use Utopia\Balancer\Algorithm\First;
//! use Utopia\Balancer\Balancer;
//! use Utopia\Balancer\Option;
//!
//! $balancer = new Balancer(new First());
//! $balancer
//!     ->addOption(new Option(['dc' => 'fra-1', 'cpu' => 91]))
//!     ->addOption(new Option(['dc' => 'lon-1', 'cpu' => 35]))
//!     ->addFilter(fn (Option $o) => $o->getState('cpu') < 50);
//!
//! echo $balancer->run()->getState('dc'), "\n"; // lon-1
//! ```
//!
//! # PHP
//!
//! This crate replaces `utopia-php/balancer`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Balancer\Balancer` | [`Balancer`] (generic over the option type) |
//! | `Balancer::run()`, `getFilteredOptions()`, `getOptions()`, `getAlgo()` | [`Balancer::run`] (and [`Balancer::pick`] for the position), [`Balancer::filtered`], [`Balancer::options`], [`Balancer::algorithm`] |
//! | `Balancer::addOption()`, `addFilter()` | [`Balancer::add_option`], [`Balancer::add_filter`] |
//! | `Utopia\Balancer\Algorithm` | [`Algorithm`] (`run()` is [`Algorithm::pick`], returning a position) |
//! | `Algorithm\First`, `Last`, `Random`, `RoundRobin` | [`First`], [`Last`], [`Random`], [`RoundRobin`] |
//! | `RoundRobin::getIndex()`, `setIndex()` | [`RoundRobin::index`], [`RoundRobin::set_index`] |
//! | `Utopia\Balancer\Option` | the option type you balance (`T`): a struct with typed fields, not a bag of state (the deprecated [`Candidate`] is the bag) |
//! | `\ValueError`, `\TypeError` | [`Error::Value`], [`Error::Type`] |
//!
//! `Utopia\Balancer\Group` has no counterpart here yet: it records to
//! `utopia-telemetry`, which is not in this repository yet.
//!
//! PHP shares `Option` objects between balancers by reference, so state set
//! on one is seen by all. In Rust, share an `Arc<Mutex<_>>` of your option
//! type for the same effect, or clone values when every balancer may hold its
//! own copy.
//!
//! PHP's `Random` draws from the process-wide engine that `mt_srand()` seeds;
//! each [`Random`] here owns its generator, and [`Random::seeded`] gives the
//! sequence PHP draws after `mt_srand($seed)`. [`Random::with_source`] draws
//! from any [`Source`] instead, as the PHP extension does from PHP's engine.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod algorithm;
mod balancer;
mod candidate;
mod error;

pub use algorithm::{Algorithm, First, Last, Random, RoundRobin, Source};
pub use balancer::{Balancer, Filter};
#[allow(deprecated)]
pub use candidate::Candidate;
pub use error::Error;

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;
