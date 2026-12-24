//! What the configuration writes of Functions and Sites read, validated as the SDK metadata of
//! [`Field`] and [`VariableField`] declares it. A `Kept` input is `None` when an update leaves the
//! value as it is.

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::unported::{Reason, refuse};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use php_std::value::truthy;
use serde_json::{Value, json};
use utopia_validators::object::{
    ArrayList, Boolean, Nullable as OrNull, Range, Text as TextRule, Validator, WhiteList,
};

use crate::configuration::{Field, Nullable};
use crate::specifications::{Allowed, DEFAULT_SITE_BUILD};
use crate::variables::VariableField;

/// `APP_LIMIT_ARRAY_SCOPES_SIZE`.
const LIMIT_SCOPES: usize = 200;
/// `APP_COMPUTE_DEPLOYMENT_MAX_RETENTION`: 100 years, in days.
const MAX_RETENTION: i64 = 36500;

/// This image does not carry the frameworks, the templates or the scopes a request names.
#[derive(Debug, Clone, Copy)]
pub struct MissingCatalog;

impl Reason for MissingCatalog {
    fn name(self) -> &'static str {
        "missingCatalog"
    }

    fn message(self) -> &'static str {
        "The catalog of frameworks, templates or scopes is unavailable."
    }
}

macro_rules! input {
    ($(#[$doc:meta])* $name:ident $(($argument:ident: $kind:ty))? -> $output:ty, $field:expr, |$context:ident, $key:ident| $read:expr) => {
        $(#[$doc])*
        pub struct $name $((pub $kind))?;

        impl Parameter for $name {
            fn metadata(&self) -> Value {
                $(let Self($argument) = *self;)?
                $field.metadata()
            }
        }

        impl Input for $name {
            type Output = $output;

            fn read(&self, $context: &mut Context, $key: &str) -> Result<$output> {
                $(let Self($argument) = *self;)?
                $read
            }
        }
    };
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn number(value: &Value) -> i64 {
    Range::value(value).unwrap_or_default()
}

fn list(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().map(text).collect()
}

fn kept<T>(context: &Context, key: &str, rule: impl Validator, cast: fn(&Value) -> T) -> Result<Option<T>> {
    let value = context.optional(key, Value::Null, &OrNull(rule))?;
    Ok((!value.is_null()).then(|| cast(&value)))
}

input!(OptionalText(max: usize) -> String, Field::Text(max), |context, key| {
    Ok(context.optional_str(key, "", &TextRule::with_min(max, 0))?.unwrap_or_default())
});
input!(KeptText(max: usize) -> Option<String>, Nullable(Field::Text(max)), |context, key| {
    kept(context, key, TextRule::with_min(max, 0), text)
});
input!(Flag(default: bool) -> bool, Field::Flag(default), |context, key| {
    Ok(truthy(&context.optional(key, Value::Bool(default), &Boolean::STRICT)?))
});
input!(KeptFlag -> Option<bool>, Nullable(Field::Flag(false)), |context, key| {
    kept(context, key, Boolean::STRICT, truthy)
});
input!(Directory -> String, Field::Directory, |context, key| {
    Ok(context.optional_str(key, "", &DirectoryRule)?.unwrap_or_default())
});
input!(Patterns -> Vec<String>, Field::Patterns, |context, key| {
    Ok(list(&context.optional(key, json!([]), &patterns())?))
});
input!(KeptPatterns -> Option<Vec<String>>, Nullable(Field::Patterns), |context, key| {
    kept(context, key, patterns(), list)
});
input!(Retention -> i64, Field::Retention, |context, key| {
    Ok(number(&context.optional(key, json!(0), &Range::new(0, MAX_RETENTION))?))
});
input!(KeptRetention -> Option<i64>, Nullable(Field::Retention), |context, key| {
    kept(context, key, Range::new(0, MAX_RETENTION), number)
});
input!(Scopes -> Vec<String>, Field::Scopes, |context, key| {
    let rule = scopes(context)?;
    Ok(list(&context.optional(key, json!([]), &rule)?))
});
input!(KeptScopes -> Option<Vec<String>>, Nullable(Field::Scopes), |context, key| {
    let rule = scopes(context)?;
    kept(context, key, rule, list)
});
input!(
    /// The framework of a site, which every write names.
    Framework -> String, Field::Framework, |context, key| {
        let Some(frameworks) = context.state.site_frameworks.as_deref() else {
            return Err(refuse(context, MissingCatalog));
        };
        let frameworks: Vec<&str> = frameworks.iter().map(|framework| framework.key.as_str()).collect();
        context.required_str(key, &WhiteList::strict(&frameworks))
    }
);
input!(BuildRuntime -> String, Field::BuildRuntime, |context, key| {
    context.required_str(key, &runtimes())
});
input!(
    /// Empty keeps the runtime.
    UpdatedBuildRuntime -> String, Field::UpdatedBuildRuntime, |context, key| {
        Ok(context.optional_str(key, "", &runtimes())?.unwrap_or_default())
    }
);
input!(Adapter -> String, Field::Adapter, |context, key| {
    Ok(context.optional_str(key, "", &WhiteList::new(&["static", "ssr"]))?.unwrap_or_default())
});
input!(KeptAdapter -> Option<String>, Nullable(Field::Adapter), |context, key| {
    kept(context, key, WhiteList::new(&["static", "ssr"]), text)
});
input!(SiteTimeout -> i64, Field::SiteTimeout, |context, key| {
    let rule = Range::new(1, context.state.config.sites_timeout);
    Ok(number(&context.optional(key, json!(30), &rule)?))
});
input!(KeptSiteTimeout -> Option<i64>, Nullable(Field::SiteTimeout), |context, key| {
    kept(context, key, Range::new(1, context.state.config.sites_timeout), number)
});
input!(
    /// The size a site builds on, by default [`DEFAULT_SITE_BUILD`] where the
    /// server and the plan allow it.
    SiteBuildSpecification -> String, Field::Specification("buildSpecifications"), |context, key| {
        let allowed = Allowed::new(context.state.hooks.plan(context), &context.state.config, "buildSpecifications");
        let default = allowed.default_or(DEFAULT_SITE_BUILD);
        Ok(context.optional_str(key, default, &allowed)?.unwrap_or_default())
    }
);
input!(RuntimeSpecification -> String, Field::Specification("runtimeSpecifications"), |context, key| {
    let allowed = Allowed::new(context.state.hooks.plan(context), &context.state.config, "runtimeSpecifications");
    Ok(context.optional_str(key, allowed.default(), &allowed)?.unwrap_or_default())
});
input!(
    KeptSpecification(plan_key: &'static str) -> Option<String>,
    Nullable(Field::Specification(plan_key)),
    |context, key| {
        let allowed = Allowed::new(context.state.hooks.plan(context), &context.state.config, plan_key);
        kept(context, key, allowed, text)
    }
);
input!(VariableKey -> String, VariableField::Key, |context, key| {
    context.required_str(key, &VariableName)
});
input!(KeptVariableKey -> Option<String>, VariableField::UpdatedKey, |context, key| {
    kept(context, key, VariableName, text)
});
input!(VariableValue -> String, VariableField::Value, |context, key| {
    context.required_str(key, &TextRule::with_min(8192, 0))
});

fn patterns() -> ArrayList<TextRule> {
    ArrayList::new(TextRule::new(128), LIMIT_ARRAY_PARAMS_SIZE)
}

fn scopes(context: &mut Context) -> Result<ArrayList<WhiteList>> {
    let Some(scopes) = context.state.project_scopes.as_deref() else {
        return Err(refuse(context, MissingCatalog));
    };
    let scopes: Vec<&str> = scopes.iter().map(|scope| scope.id()).collect();
    Ok(ArrayList::new(WhiteList::strict(&scopes), LIMIT_SCOPES))
}

fn runtimes() -> WhiteList {
    let runtimes: Vec<String> = appwrite_core::runtimes::catalog().map(|runtime| runtime.id()).collect();
    WhiteList::strict(&runtimes.iter().map(String::as_str).collect::<Vec<_>>())
}

/// `Appwrite\Vcs\Validator\Directory`: a directory inside a repository checkout, relative to its
/// root. A leading `/` or `./` anchors at the root; a `..` segment would leave the checkout.
struct DirectoryRule;

impl DirectoryRule {
    const LENGTH: usize = 128;
}

impl Validator for DirectoryRule {
    fn description(&self) -> String {
        format!(
            "Value must be a directory inside the repository, at most {} chars long, without `..` or `.git` segments or control characters.",
            Self::LENGTH
        )
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|value| {
            value.chars().count() <= Self::LENGTH
                && !value.bytes().any(|byte| byte.is_ascii_control())
                && value.split('/').all(|segment| segment != ".." && !segment.eq_ignore_ascii_case(".git"))
        })
    }
}

/// `Compute\Validator\VariableKey`: a name a container takes as an environment variable.
struct VariableName;

impl VariableName {
    const LENGTH: usize = 255;
}

impl Validator for VariableName {
    fn description(&self) -> String {
        format!(
            "Value must contain only letters, digits and underscores and must not start with a digit, and be at most {} chars.",
            Self::LENGTH
        )
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|value| {
            !value.is_empty()
                && value.len() <= Self::LENGTH
                && !value.as_bytes()[0].is_ascii_digit()
                && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `tests/unit/Vcs/Validator/DirectoryTest.php`.
    #[test]
    fn a_directory_stays_inside_the_repository() {
        for valid in ["", "/", "./", "packages/web", "/apps/my site", "a..b", ".github", &"é".repeat(128)] {
            assert!(DirectoryRule.is_valid(&json!(valid)), "{valid}");
        }
        for invalid in ["..", "../a", "a/../b", ".git", "a/.GIT/b", "a\nb", "a\u{7f}", &"a".repeat(129)] {
            assert!(!DirectoryRule.is_valid(&json!(invalid)), "{invalid}");
        }
        assert!(!DirectoryRule.is_valid(&json!(1)));
    }

    #[test]
    fn a_variable_name_is_an_identifier() {
        for valid in ["A", "_", "API_KEY_2", &"a".repeat(255)] {
            assert!(VariableName.is_valid(&json!(valid)), "{valid}");
        }
        for invalid in ["", "2A", "MY-VAR", "a.b", "é", "A\t", &"a".repeat(256)] {
            assert!(!VariableName.is_valid(&json!(invalid)), "{invalid}");
        }
    }
    /// A variable's inputs say what [`VariableField`] declares.
    #[test]
    fn a_variable_s_inputs_keep_its_metadata() {
        for (input, field) in [
            (Flag(true).metadata(), VariableField::Secret),
            (OptionalText(1024).metadata(), VariableField::Description),
            (KeptText(8192).metadata(), VariableField::UpdatedValue),
            (KeptFlag.metadata(), VariableField::UpdatedSecret),
            (KeptText(1024).metadata(), VariableField::UpdatedDescription),
        ] {
            assert_eq!(input, field.metadata());
        }
    }
}
