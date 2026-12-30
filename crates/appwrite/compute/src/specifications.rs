//! The sizes a function or site can build and run on (`Compute\Base` and
//! `Compute\Validator\Specification`): those of `app/config/specifications.php` that this server
//! can run and the project's plan includes.

use appwrite_core::Result;
use appwrite_core::config::Config;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_runtimes::{DEFAULT_SPECIFICATION, SPECIFICATIONS, Specification};
use serde::Serialize;
use serde_json::{Map, Value, json};
use utopia_validators::object::{Validator, WhiteList};

/// `APP_SITES_BUILD_SPECIFICATION_DEFAULT`.
pub const DEFAULT_SITE_BUILD: &str = "s-2vcpu-2gb";

pub struct SpecificationType;

impl Input for SpecificationType {
    /// The plan's list of the specifications it includes for this type.
    type Output = &'static str;

    fn read(&self, context: &mut Context, name: &str) -> Result<&'static str> {
        let kind = context.optional_str(name, "runtimes", &WhiteList::new(&["runtimes", "builds"]))?;
        // The validator ignores case and the choice does not: `BUILDS` lists the runtimes'.
        Ok(if kind.as_deref() == Some("builds") { "buildSpecifications" } else { "runtimeSpecifications" })
    }
}

impl Parameter for SpecificationType {
    fn metadata(&self) -> Value {
        json!({"validator":"WhiteList","values":["runtimes","builds"],"default":"runtimes","optional":true,"strict":false})
    }
}

/// The sizes this server can run.
fn available(config: &Config) -> impl Iterator<Item = Specification> {
    let (cpus, memory) = (config.compute_cpus, config.compute_memory);
    SPECIFICATIONS
        .iter()
        .copied()
        .filter(move |size| (cpus == 0.0 || size.cpus <= cpus) && (memory == 0.0 || size.memory as f64 <= memory))
}

/// The sizes `plan` lists under `key`, or `None` when it does not limit them.
fn included<'a>(plan: Option<&'a Map<String, Value>>, key: &str) -> Option<Vec<&'a str>> {
    let sizes = plan?.get(key)?;
    Some(sizes.as_array().into_iter().flatten().filter_map(Value::as_str).collect())
}

/// The sizes a new function or site may take.
pub struct Allowed {
    slugs: Vec<&'static str>,
    has_plan: bool,
    limited: bool,
}

impl Allowed {
    pub fn for_plan(context: &ActionContext<'_>, key: &str) -> Self {
        Self::new(context.plan(), context.config(), key)
    }

    fn new(plan: Option<Map<String, Value>>, config: &Config, key: &str) -> Self {
        let included = included(plan.as_ref(), key);
        let slugs = available(config)
            .map(|size| size.slug)
            .filter(|slug| included.as_ref().is_none_or(|included| included.contains(slug)))
            .collect();
        Self { slugs, has_plan: plan.as_ref().is_some_and(|plan| !plan.is_empty()), limited: included.is_some() }
    }

    /// The largest size without a plan, the smallest a plan includes with one
    /// (`Base::getDefaultSpecification()`).
    pub fn default(&self) -> &'static str {
        self.largest_or_smallest().unwrap_or(DEFAULT_SPECIFICATION)
    }

    /// `preferred` unless the plan lists its sizes, or this server can't run it.
    pub fn default_or(&self, preferred: &'static str) -> &'static str {
        if !self.limited && self.slugs.contains(&preferred) {
            return preferred;
        }
        self.largest_or_smallest().unwrap_or(preferred)
    }

    fn largest_or_smallest(&self) -> Option<&'static str> {
        if self.has_plan { self.slugs.first() } else { self.slugs.last() }.copied()
    }
}

impl Validator for Allowed {
    fn description(&self) -> String {
        format!("Specification must be one of: {}", self.slugs.join(", "))
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|slug| self.slugs.contains(&slug))
    }
}

/// `Response\Model\Specification`.
#[derive(Debug, Serialize, PartialEq)]
struct Item {
    memory: i64,
    cpus: f64,
    enabled: bool,
    slug: &'static str,
}

#[derive(Serialize)]
pub struct SpecificationList {
    total: usize,
    specifications: Vec<Item>,
}

/// The sizes this server can run, `enabled` when the plan includes them. Those larger than the
/// plan's largest stay, to show what a higher plan unlocks; smaller ones are left out
/// (`Base::getPlanSpecifications()`).
pub fn list(context: &ActionContext<'_>, key: &str, total: bool) -> SpecificationList {
    planned(context.plan().as_ref(), context.config(), key, total)
}

fn planned(plan: Option<&Map<String, Value>>, config: &Config, key: &str, total: bool) -> SpecificationList {
    let included = included(plan, key);
    let mut items: Vec<Item> = available(config)
        .map(|Specification { slug, memory, cpus }| {
            let enabled = included.as_ref().is_none_or(|included| included.contains(&slug));
            Item { memory, cpus, enabled, slug }
        })
        .collect();

    let enabled = || items.iter().filter(|item| item.enabled);
    let most_cpus = enabled().map(|item| item.cpus).fold(0.0, f64::max);
    let most_memory = enabled().map(|item| item.memory).max().unwrap_or(0);
    items.retain(|item| item.enabled || item.cpus > most_cpus || item.memory > most_memory);

    SpecificationList { total: if total { items.len() } else { 0 }, specifications: items }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(cpus: f64, memory: f64) -> Config {
        Config { compute_cpus: cpus, compute_memory: memory, ..Config::from_env() }
    }

    fn plan(sizes: &[&str]) -> Option<Map<String, Value>> {
        json!({"buildSpecifications": sizes}).as_object().cloned()
    }

    #[test]
    fn the_default_depends_on_the_server_and_the_plan() {
        let key = "buildSpecifications";
        let unlimited = Allowed::new(None, &config(0.0, 0.0), key);
        assert_eq!(unlimited.default(), "s-8vcpu-8gb");
        assert_eq!(unlimited.default_or(DEFAULT_SITE_BUILD), DEFAULT_SITE_BUILD);

        let small = Allowed::new(None, &config(1.0, 512.0), key);
        assert_eq!(small.default(), "s-1vcpu-512mb");
        assert_eq!(small.default_or(DEFAULT_SITE_BUILD), "s-1vcpu-512mb");
        assert!(!small.is_valid(&json!("s-1vcpu-1gb")) && !small.is_valid(&json!("")));

        let paid = Allowed::new(plan(&["s-4vcpu-4gb", "s-2vcpu-4gb"]), &config(0.0, 0.0), key);
        assert_eq!((paid.default(), paid.default_or(DEFAULT_SITE_BUILD)), ("s-2vcpu-4gb", "s-2vcpu-4gb"));
        // A plan that does not list build sizes keeps the preferred one.
        let other = Allowed::new(json!({"name": "Pro"}).as_object().cloned(), &config(0.0, 0.0), key);
        assert_eq!((other.default(), other.default_or(DEFAULT_SITE_BUILD)), ("s-0.5vcpu-512mb", DEFAULT_SITE_BUILD));

        let none = Allowed::new(plan(&[]), &config(0.0, 0.0), key);
        assert_eq!((none.default(), none.default_or(DEFAULT_SITE_BUILD)), (DEFAULT_SPECIFICATION, DEFAULT_SITE_BUILD));
    }

    #[test]
    fn a_plan_shows_what_a_higher_one_unlocks() {
        let shown = |plan: Option<&Map<String, Value>>, config: &Config| -> Vec<(&str, bool)> {
            let list = planned(plan, config, "buildSpecifications", true);
            assert_eq!(list.total, list.specifications.len());
            list.specifications.iter().map(|item| (item.slug, item.enabled)).collect()
        };
        assert_eq!(shown(None, &config(1.0, 512.0)), [("s-0.5vcpu-512mb", true), ("s-1vcpu-512mb", true)]);
        assert_eq!(
            shown(plan(&["s-2vcpu-4gb"]).as_ref(), &config(4.0, 0.0)),
            [("s-2vcpu-4gb", true), ("s-4vcpu-4gb", false), ("s-4vcpu-8gb", false)]
        );
        assert_eq!(planned(None, &config(0.0, 0.0), "buildSpecifications", false).total, 0);
    }
}
