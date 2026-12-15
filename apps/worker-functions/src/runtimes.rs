//! Hardcoded runtime, compute specification, and scope catalogs matching
//! `vendor/appwrite/php-runtimes`, `app/config/specifications.php`,
//! `app/config/scopes/compute.php`, and `app/init/constants.php`.

use std::collections::HashMap;

use utopia_system::{Arch, System};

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

/// Always-granted scopes from `app/config/scopes/compute.php` for `functions`.
pub const COMPUTE_SCOPES_FUNCTIONS: &[&str] = &[];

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

/// Resolved runtime entry returned to the execution pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeInfo {
    pub key: String,
    pub name: &'static str,
    pub version: &'static str,
    pub image: String,
    pub start_command: &'static str,
}

struct RuntimeSpec {
    family: &'static str,
    name: &'static str,
    start_command: &'static str,
    versions: &'static [(&'static str, &'static [Arch])],
}

const ALL_ARCHES: &[Arch] = &[Arch::X86, Arch::Arm64, Arch::ArmV7, Arch::ArmV8];
const X86_ARM64: &[Arch] = &[Arch::X86, Arch::Arm64];
const X86_ONLY: &[Arch] = &[Arch::X86];

/// Exact runtime families and versions from `appwrite/php-runtimes` (`Runtimes.php`).
const CATALOG: &[RuntimeSpec] = &[
    RuntimeSpec {
        family: "node",
        name: "Node.js",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("14.5", ALL_ARCHES),
            ("16.0", ALL_ARCHES),
            ("18.0", ALL_ARCHES),
            ("19.0", X86_ARM64),
            ("20.0", X86_ARM64),
            ("21.0", X86_ARM64),
            ("22", X86_ARM64),
            ("23", X86_ARM64),
            ("24", X86_ARM64),
            ("25", X86_ARM64),
            ("26", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "php",
        name: "PHP",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("8.0", ALL_ARCHES),
            ("8.1", ALL_ARCHES),
            ("8.2", ALL_ARCHES),
            ("8.3", ALL_ARCHES),
            ("8.4", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "ruby",
        name: "Ruby",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("3.0", ALL_ARCHES),
            ("3.1", ALL_ARCHES),
            ("3.2", ALL_ARCHES),
            ("3.3", ALL_ARCHES),
            ("3.4", ALL_ARCHES),
            ("4.0", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "python",
        name: "Python",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("3.8", ALL_ARCHES),
            ("3.9", ALL_ARCHES),
            ("3.10", ALL_ARCHES),
            ("3.11", ALL_ARCHES),
            ("3.12", ALL_ARCHES),
            ("3.13", ALL_ARCHES),
            ("3.14", ALL_ARCHES),
            ("3.15", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "python-ml",
        name: "Python (ML)",
        start_command: "bash helpers/server.sh",
        versions: &[("3.11", X86_ARM64), ("3.12", X86_ARM64), ("3.13", X86_ARM64)],
    },
    RuntimeSpec {
        family: "deno",
        name: "Deno",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("1.21", X86_ONLY),
            ("1.24", X86_ONLY),
            ("1.35", X86_ONLY),
            ("1.40", X86_ARM64),
            ("1.46", X86_ARM64),
            ("2.0", X86_ARM64),
            ("2.5", X86_ARM64),
            ("2.6", X86_ARM64),
            ("2.9", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "dart",
        name: "Dart",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("2.15", ALL_ARCHES),
            ("2.16", ALL_ARCHES),
            ("2.17", ALL_ARCHES),
            ("2.18", ALL_ARCHES),
            ("2.19", ALL_ARCHES),
            ("3.0", ALL_ARCHES),
            ("3.1", ALL_ARCHES),
            ("3.3", ALL_ARCHES),
            ("3.5", ALL_ARCHES),
            ("3.8", ALL_ARCHES),
            ("3.9", ALL_ARCHES),
            ("3.10", ALL_ARCHES),
            ("3.11", ALL_ARCHES),
            ("3.12", ALL_ARCHES),
            ("3.13", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "dotnet",
        name: ".NET",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("6.0", ALL_ARCHES),
            ("7.0", ALL_ARCHES),
            ("8.0", ALL_ARCHES),
            ("10", ALL_ARCHES),
            ("11", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "java",
        name: "Java",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("8.0", ALL_ARCHES),
            ("11.0", ALL_ARCHES),
            ("17.0", ALL_ARCHES),
            ("18.0", ALL_ARCHES),
            ("21.0", ALL_ARCHES),
            ("22", ALL_ARCHES),
            ("25", ALL_ARCHES),
            ("27", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "swift",
        name: "Swift",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("5.5", ALL_ARCHES),
            ("5.8", ALL_ARCHES),
            ("5.9", ALL_ARCHES),
            ("5.10", ALL_ARCHES),
            ("6.2", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "kotlin",
        name: "Kotlin",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("1.6", ALL_ARCHES),
            ("1.8", ALL_ARCHES),
            ("1.9", ALL_ARCHES),
            ("2.0", ALL_ARCHES),
            ("2.3", ALL_ARCHES),
            ("2.5", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "cpp",
        name: "C++",
        start_command: "bash helpers/server.sh",
        versions: &[("17", ALL_ARCHES), ("20", ALL_ARCHES)],
    },
    RuntimeSpec {
        family: "bun",
        name: "Bun",
        start_command: "bash helpers/server.sh",
        versions: &[("1.0", X86_ARM64), ("1.1", X86_ARM64), ("1.2", X86_ARM64), ("1.3", X86_ARM64), ("1.4", X86_ARM64)],
    },
    RuntimeSpec {
        family: "go",
        name: "Go",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("1.23", X86_ARM64),
            ("1.24", X86_ARM64),
            ("1.25", X86_ARM64),
            ("1.26", X86_ARM64),
            ("1.27", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "rust",
        name: "Rust",
        start_command: "bash helpers/server.sh",
        versions: &[("1.83", X86_ARM64), ("1.99", X86_ARM64)],
    },
    RuntimeSpec {
        family: "static",
        name: "Static",
        start_command: "bash helpers/server.sh",
        versions: &[("1", X86_ARM64)],
    },
    RuntimeSpec {
        family: "flutter",
        name: "Flutter",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("3.24", X86_ARM64),
            ("3.27", X86_ARM64),
            ("3.29", X86_ARM64),
            ("3.32", X86_ARM64),
            ("3.35", X86_ARM64),
            ("3.38", X86_ARM64),
            ("3.41", X86_ARM64),
            ("3.44", X86_ARM64),
            ("3.47", X86_ARM64),
        ],
    },
];

/// Pre-built `v5` and `v2` runtime maps for the current host architecture.
#[derive(Debug, Clone)]
pub struct RuntimeRegistry {
    v5: HashMap<String, RuntimeInfo>,
    v2: HashMap<String, RuntimeInfo>,
}

impl RuntimeRegistry {
    /// Builds runtime maps for the current host architecture (matching `app/config/runtimes.php`
    /// and `app/config/runtimes-v2.php`).
    pub fn for_host(v2_allowlist: &[String]) -> Self {
        let arch = System::new().arch_enum().ok();
        Self::for_arch(arch, v2_allowlist)
    }

    pub fn for_arch(arch: Option<Arch>, v2_allowlist: &[String]) -> Self {
        Self { v5: build_map("v5", arch, &[]), v2: build_map("v2", arch, v2_allowlist) }
    }

    /// Resolves a runtime for a function's `version` (`"v2"` vs everything else -> `"v5"`).
    pub fn get(&self, version: &str, runtime_key: &str) -> Option<&RuntimeInfo> {
        let map = if version == "v2" { &self.v2 } else { &self.v5 };
        map.get(runtime_key)
    }
}

fn build_map(or_version: &str, arch: Option<Arch>, allowlist: &[String]) -> HashMap<String, RuntimeInfo> {
    let mut map = HashMap::new();
    for spec in CATALOG {
        for &(ver, supports) in spec.versions {
            if let Some(current) = arch
                && !supports.contains(&current)
            {
                continue;
            }
            let key = format!("{}-{ver}", spec.family);
            if !allowlist.is_empty() && !allowlist.iter().any(|allowed| allowed == &key) {
                continue;
            }
            map.insert(
                key.clone(),
                RuntimeInfo {
                    key,
                    name: spec.name,
                    version: ver,
                    image: format!("openruntimes/{}:{or_version}-{ver}", spec.family),
                    start_command: spec.start_command,
                },
            );
        }
    }
    map
}

/// `Appwrite\Deployment\Deployments::scopes($function)`.
pub fn function_scopes(function_scopes: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(function_scopes.len() + COMPUTE_SCOPES_FUNCTIONS.len());
    for scope in function_scopes.iter().map(String::as_str).chain(COMPUTE_SCOPES_FUNCTIONS.iter().copied()) {
        if !out.iter().any(|existing| existing == scope) {
            out.push(scope.to_owned());
        }
    }
    out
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
