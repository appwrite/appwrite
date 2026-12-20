//! Runtime selection and deployment scopes for both sides of the functions queue.
#![forbid(unsafe_code)]

use std::collections::HashMap;
use utopia_system::{Arch, System};

/// Always-granted scopes from `app/config/scopes/compute.php` for `functions`.
pub const COMPUTE_SCOPES_FUNCTIONS: &[&str] = &[];

/// Resolved runtime entry returned to the execution pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeInfo {
    pub key: String,
    pub name: &'static str,
    pub version: &'static str,
    pub image: String,
    pub start_command: &'static str,
}

impl RuntimeInfo {
    /// Deployments::defaultStartCommand for functions (app/config/function-frameworks.php).
    pub fn function_start_command(&self, framework: &str) -> &'static str {
        match framework {
            "express" | "nestjs" => "bash helpers/express/server.sh",
            "flask" => "bash helpers/flask/server.sh",
            "django" => "bash helpers/django/server.sh",
            _ => self.start_command,
        }
    }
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
    /// SDK catalogs list all runtime versions in declaration order, independent of host support.
    pub fn all_keys() -> impl Iterator<Item = String> {
        CATALOG
            .iter()
            .flat_map(|spec| spec.versions.iter().map(move |(version, _)| format!("{}-{version}", spec.family)))
    }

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

/// `APP_COMPUTE_SPECIFICATION_DEFAULT`.
pub const DEFAULT_SPECIFICATION: &str = "s-1vcpu-512mb";
/// `APP_COMPUTE_CPUS_DEFAULT`.
pub const DEFAULT_CPUS: f64 = 0.5;
/// `APP_COMPUTE_MEMORY_DEFAULT`.
pub const DEFAULT_MEMORY: i64 = 512;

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
