//! Domain availability policy for Console reads.
use crate::platform::Context;
use crate::platform::params::{Input, Parameter};
use crate::{Error, ErrorType, Result};
use serde_json::{Value, json};
use utopia_validators::object::{Domain, Restriction, Validator, WhiteList};

pub enum ResourceType {
    Rules,
}

pub struct ResourceKind;

impl Parameter for ResourceKind {
    fn metadata(&self) -> Value {
        json!({"validator":"WhiteList","strict":false,"values":["rules"],"default":"","enum":{"name":"ConsoleResourceType"}})
    }
}

impl Input for ResourceKind {
    type Output = ResourceType;

    fn read(&self, context: &mut Context, name: &str) -> Result<ResourceType> {
        match context.required_str(name, &WhiteList::new(&["rules"]))?.as_str() {
            "rules" => Ok(ResourceType::Rules),
            _ => Err(Error::with_message(ErrorType::GeneralArgumentInvalid, "Invalid type")),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RuleDomains {
    validator: Domain,
    denied: Vec<String>,
}

impl RuleDomains {
    pub(crate) fn new(sites: Vec<String>, functions: Vec<String>, deny_list: &str) -> Self {
        let mut validator = Domain::default();
        for (domains, prefixes) in [(&sites, &["commit-", "branch-"][..]), (&functions, &[][..])] {
            for domain in domains {
                let levels = domain.split('.').count() as i64 + 1;
                validator.restrictions.push(Restriction::new(
                    domain,
                    Some(levels),
                    prefixes.iter().map(|s| (*s).to_owned()).collect(),
                ));
            }
        }
        // The level restrictions already forbid the sites and functions roots.
        let denied =
            deny_list.split(',').map(str::trim).filter(|s| !s.is_empty() && *s != "0").map(str::to_owned).collect();
        Self { validator, denied }
    }

    pub(crate) fn validate(&self, domain: &str, hostnames: &[String]) -> Result<()> {
        if !self.validator.is_valid(&Value::from(domain)) || hostnames.iter().chain(&self.denied).any(|s| s == domain) {
            return Err(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                "This domain name is not allowed. Please use a different domain.",
            ));
        }
        utopia_domains::Domain::new(domain).map_err(|_| {
            Error::with_message(ErrorType::GeneralArgumentInvalid, "Domain may not start with http:// or https://.")
        })?;
        Ok(())
    }
}
