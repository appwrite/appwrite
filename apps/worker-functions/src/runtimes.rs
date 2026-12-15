//! Hardcoded runtime, compute specification, and scope catalogs matching
//! `vendor/appwrite/php-runtimes`, `app/config/specifications.php`,
//! `app/config/scopes/compute.php`, and `app/init/constants.php`.

pub use appwrite_runtimes::{RuntimeRegistry, function_scopes};
#[cfg(test)]
use utopia_system::Arch;

/// `APP_VERSION_STABLE` in `app/init/constants.php`.
pub const APP_VERSION_STABLE: &str = "2.8.0";
/// `APP_COMPUTE_SPECIFICATION_DEFAULT`.
pub const DEFAULT_SPECIFICATION: &str = "s-1vcpu-512mb";
/// `APP_COMPUTE_CPUS_DEFAULT`.
pub const DEFAULT_CPUS: f64 = 0.5;
/// `APP_COMPUTE_MEMORY_DEFAULT`.
pub const DEFAULT_MEMORY: i64 = 512;
/// `API_KEY_EPHEMERAL`.
pub const API_KEY_EPHEMERAL: &str = "ephemeral";
/// `Appwrite\Auth\Key::PURPOSE_CLAIM` / `Key::PURPOSE`.
pub const KEY_PURPOSE_CLAIM: &str = "purpose";
pub const KEY_PURPOSE: &str = "key";

/// A compute specification from `app/config/specifications.php`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Specification {
    pub slug: &'static str,
    pub memory: i64,
    pub cpus: f64,
}

const SPECIFICATIONS: &[Specification] = &[
    Specification { slug: "s-0.5vcpu-512mb", memory: 512, cpus: 0.5 },
    Specification { slug: "s-1vcpu-512mb", memory: 512, cpus: 1.0 },
    Specification { slug: "s-1vcpu-1gb", memory: 1024, cpus: 1.0 },
    Specification { slug: "s-2vcpu-2gb", memory: 2048, cpus: 2.0 },
    Specification { slug: "s-2vcpu-4gb", memory: 4096, cpus: 2.0 },
    Specification { slug: "s-4vcpu-4gb", memory: 4096, cpus: 4.0 },
    Specification { slug: "s-4vcpu-8gb", memory: 8192, cpus: 4.0 },
    Specification { slug: "s-8vcpu-4gb", memory: 4096, cpus: 8.0 },
    Specification { slug: "s-8vcpu-8gb", memory: 8192, cpus: 8.0 },
];

/// Looks up a compute specification by slug, falling back to [`DEFAULT_SPECIFICATION`].
pub fn specification(slug: &str) -> Specification {
    let key = if slug.is_empty() { DEFAULT_SPECIFICATION } else { slug };
    SPECIFICATIONS.iter().copied().find(|s| s.slug == key).unwrap_or(Specification {
        slug: DEFAULT_SPECIFICATION,
        memory: DEFAULT_MEMORY,
        cpus: DEFAULT_CPUS,
    })
}

/// `Appwrite\Deployment\Deployments::startCommand($deployment, $default)`.
pub fn start_command(deployment_command: &str, default: &str) -> String {
    if deployment_command.is_empty() || deployment_command == default {
        return default.to_owned();
    }
    let escaped = deployment_command.replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$");
    format!("cd /usr/local/server/src/function/ && {escaped}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_php_constants() {
        let constants = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/init/constants.php"))
            .expect("app/init/constants.php");
        let line = constants.lines().find(|l| l.starts_with("const APP_VERSION_STABLE")).expect("APP_VERSION_STABLE");
        assert!(line.contains(&format!("'{APP_VERSION_STABLE}'")), "{line}");
    }

    #[test]
    fn specifications_match_php_config() {
        let specs_php =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/config/specifications.php"))
                .expect("app/config/specifications.php");
        let count = specs_php.matches("'slug' =>").count();
        assert_eq!(SPECIFICATIONS.len(), count, "app/config/specifications.php changed; update SPECIFICATIONS");
    }

    #[test]
    fn compute_scopes_match_php_config() {
        let php = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/config/scopes/compute.php"))
            .expect("app/config/scopes/compute.php");
        assert!(
            php.contains("'functions' => []"),
            "app/config/scopes/compute.php changed; update COMPUTE_SCOPES_FUNCTIONS"
        );
    }

    #[test]
    fn resolves_v5_and_v2_runtimes_with_allowlist() {
        let reg = RuntimeRegistry::for_arch(Some(Arch::X86), &["node-18.0".into()]);
        let node22 = reg.get("v5", "node-22").unwrap();
        assert_eq!(node22.image, "openruntimes/node:v5-22");
        assert_eq!(node22.name, "Node.js");
        assert_eq!(node22.version, "22");

        let node18_v2 = reg.get("v2", "node-18.0").unwrap();
        assert_eq!(node18_v2.image, "openruntimes/node:v2-18.0");
        assert!(reg.get("v2", "node-22").is_none());
    }

    #[test]
    fn resolves_latest_runtimes_on_both_architectures() {
        for arch in [Arch::X86, Arch::Arm64] {
            let reg = RuntimeRegistry::for_arch(Some(arch), &[]);
            for (key, image) in [
                ("java-27", "openruntimes/java:v5-27"),
                ("kotlin-2.5", "openruntimes/kotlin:v5-2.5"),
                ("dotnet-11", "openruntimes/dotnet:v5-11"),
                ("flutter-3.47", "openruntimes/flutter:v5-3.47"),
            ] {
                let runtime = reg.get("v5", key).unwrap_or_else(|| panic!("{key} missing on {arch:?}"));
                assert_eq!(runtime.image, image);
            }
        }
    }

    #[test]
    fn start_command_escapes_custom_commands_like_php() {
        assert_eq!(start_command("", "bash helpers/server.sh"), "bash helpers/server.sh");
        assert_eq!(start_command("bash helpers/server.sh", "bash helpers/server.sh"), "bash helpers/server.sh");
        assert_eq!(
            start_command(r#"node "index.js" $PORT `id`"#, "bash helpers/server.sh"),
            r#"cd /usr/local/server/src/function/ && node \"index.js\" \$PORT \`id\`"#
        );
    }
}
