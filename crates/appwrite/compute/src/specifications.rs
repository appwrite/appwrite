//! The two compute specification lists expose the same choices.
use appwrite_core::Result;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use serde::Serialize;
use serde_json::{Value, json};
use utopia_validators::object::{Validator, WhiteList};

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

/// `Response\Model\Specification`.
#[derive(Clone, Serialize)]
struct Specification {
    memory: u32,
    cpus: f64,
    enabled: bool,
    slug: &'static str,
}

/// `app/config/specifications.php`: slug, memory in megabytes and CPUs.
const SPECIFICATIONS: [(&str, u32, f64); 9] = [
    ("s-0.5vcpu-512mb", 512, 0.5),
    ("s-1vcpu-512mb", 512, 1.0),
    ("s-1vcpu-1gb", 1024, 1.0),
    ("s-2vcpu-2gb", 2048, 2.0),
    ("s-2vcpu-4gb", 4096, 2.0),
    ("s-4vcpu-4gb", 4096, 4.0),
    ("s-4vcpu-8gb", 8192, 4.0),
    ("s-8vcpu-4gb", 4096, 8.0),
    ("s-8vcpu-8gb", 8192, 8.0),
];

#[derive(Serialize)]
pub struct SpecificationList {
    total: usize,
    specifications: Vec<Specification>,
}

/// `Compute\Base::getPlanSpecifications()`: what the server allows. With a plan that names its own,
/// those it leaves out are listed as disabled when they are larger than everything it includes.
pub fn list(context: &ActionContext<'_>, key: &str, total: bool) -> SpecificationList {
    let mut specifications = choices(context, key).0;
    let enabled = || specifications.iter().filter(|specification| specification.enabled);
    let cpus = enabled().map(|specification| specification.cpus).fold(0.0, f64::max);
    let memory = enabled().map(|specification| specification.memory).max().unwrap_or(0);
    specifications
        .retain(|specification| specification.enabled || specification.cpus > cpus || specification.memory > memory);

    SpecificationList { total: if total { specifications.len() } else { 0 }, specifications }
}

fn choices(context: &ActionContext<'_>, key: &str) -> (Vec<Specification>, bool) {
    let config = context.config();
    let plan = context.plan();
    let included = plan.as_ref().and_then(|plan| plan.get(key));
    let includes = |slug: &str| {
        included.is_none_or(|slugs| slugs.as_array().is_some_and(|slugs| slugs.iter().any(|item| item == slug)))
    };

    let specifications = SPECIFICATIONS
        .iter()
        .filter(|(_, memory, cpus)| {
            (config.compute_cpus == 0.0 || *cpus <= config.compute_cpus)
                && (config.compute_memory == 0.0 || f64::from(*memory) <= config.compute_memory)
        })
        .map(|&(slug, memory, cpus)| Specification { memory, cpus, enabled: includes(slug), slug })
        .collect();

    (specifications, plan.is_some_and(|plan| !plan.is_empty()))
}

/// Compute's write validator accepts only enabled specifications.
pub struct Allowed {
    slugs: Vec<&'static str>,
    has_plan: bool,
}

impl Allowed {
    pub fn for_plan(context: &ActionContext<'_>, key: &str) -> Self {
        let (choices, has_plan) = choices(context, key);
        let slugs = choices.into_iter().filter(|choice| choice.enabled).map(|choice| choice.slug).collect();
        Self { slugs, has_plan }
    }

    /// The smallest plan size, or the largest size on a server without a plan.
    pub fn default_slug(&self) -> &'static str {
        let slug = if self.has_plan { self.slugs.first() } else { self.slugs.last() };
        slug.copied().unwrap_or(crate::model::SPECIFICATION_DEFAULT)
    }
}

impl Validator for Allowed {
    fn description(&self) -> String {
        format!("Specification must be one of: {}", self.slugs.join(", "))
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|name| self.slugs.contains(&name))
    }
}
