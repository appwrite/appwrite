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
    /// Version, base image and architectures, oldest first.
    versions: &'static [(&'static str, &'static str, &'static [Arch])],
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
            ("14.5", "node:14.5.0-alpine3.12", ALL_ARCHES),
            ("16.0", "node:16.20.2-alpine3.18", ALL_ARCHES),
            ("18.0", "node:18.20.4-alpine3.20", ALL_ARCHES),
            ("19.0", "node:19.9.0-alpine3.18", X86_ARM64),
            ("20.0", "node:20.17.0-alpine3.20", X86_ARM64),
            ("21.0", "node:21.7.3-alpine3.20", X86_ARM64),
            ("22", "node:22.9.0-alpine3.20", X86_ARM64),
            ("23", "node:23.11.1-alpine3.22", X86_ARM64),
            ("24", "node:24.13.0-alpine3.23", X86_ARM64),
            ("25", "node:25.5.0-alpine3.23", X86_ARM64),
            ("26", "node:26.5.0-alpine3.24", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "php",
        name: "PHP",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("8.0", "php:8.0.30-cli-alpine3.16", ALL_ARCHES),
            ("8.1", "php:8.1.30-cli-alpine3.20", ALL_ARCHES),
            ("8.2", "php:8.2.24-cli-alpine3.20", ALL_ARCHES),
            ("8.3", "php:8.3.12-cli-alpine3.20", ALL_ARCHES),
            ("8.4", "php:8.4.17-cli-alpine3.23", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "ruby",
        name: "Ruby",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("3.0", "ruby:3.0.7-alpine3.16", ALL_ARCHES),
            ("3.1", "ruby:3.1.6-alpine3.20", ALL_ARCHES),
            ("3.2", "ruby:3.2.5-alpine3.20", ALL_ARCHES),
            ("3.3", "ruby:3.3.5-alpine3.20", ALL_ARCHES),
            ("3.4", "ruby:3.4.8-alpine3.22", ALL_ARCHES),
            ("4.0", "ruby:4.0.1-alpine3.22", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "python",
        name: "Python",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("3.8", "python:3.8.20-alpine3.20", ALL_ARCHES),
            ("3.9", "python:3.9.20-alpine3.20", ALL_ARCHES),
            ("3.10", "python:3.10.15-alpine3.20", ALL_ARCHES),
            ("3.11", "python:3.11.10-alpine3.20", ALL_ARCHES),
            ("3.12", "python:3.12.6-alpine3.20", ALL_ARCHES),
            ("3.13", "python:3.13.11-alpine3.23", ALL_ARCHES),
            ("3.14", "python:3.14.2-alpine3.23", ALL_ARCHES),
            ("3.15", "python:3.15.1-alpine3.24", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "python-ml",
        name: "Python (ML)",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("3.11", "python:3.11.10-bookworm", X86_ARM64),
            ("3.12", "python:3.12.6-bookworm", X86_ARM64),
            ("3.13", "python:3.13.11-bookworm", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "deno",
        name: "Deno",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("1.21", "denoland/deno:alpine-1.21.3", X86_ONLY),
            ("1.24", "denoland/deno:alpine-1.24.3", X86_ONLY),
            ("1.35", "denoland/deno:alpine-1.35.3", X86_ONLY),
            ("1.40", "denoland/deno:alpine-1.40.5", X86_ARM64),
            ("1.46", "denoland/deno:alpine-1.46.3", X86_ARM64),
            ("2.0", "denoland/deno:alpine-2.0.6", X86_ARM64),
            ("2.5", "denoland/deno:alpine-2.5.7", X86_ARM64),
            ("2.6", "denoland/deno:alpine-2.6.7", X86_ARM64),
            ("2.9", "denoland/deno:alpine-2.9.8", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "dart",
        name: "Dart",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("2.15", "dart:2.15.1", ALL_ARCHES),
            ("2.16", "dart:2.16.2", ALL_ARCHES),
            ("2.17", "dart:2.17.7", ALL_ARCHES),
            ("2.18", "dart:2.18.7", ALL_ARCHES),
            ("2.19", "dart:2.19.6", ALL_ARCHES),
            ("3.0", "dart:3.0.7", ALL_ARCHES),
            ("3.1", "dart:3.1.5", ALL_ARCHES),
            ("3.3", "dart:3.3.4", ALL_ARCHES),
            ("3.5", "dart:3.5.2", ALL_ARCHES),
            ("3.8", "dart:3.8", ALL_ARCHES),
            ("3.9", "dart:3.9.3", ALL_ARCHES),
            ("3.10", "dart:3.10.0", ALL_ARCHES),
            ("3.11", "dart:3.11.0", ALL_ARCHES),
            ("3.12", "dart:3.12.0", ALL_ARCHES),
            ("3.13", "dart:3.13.1", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "dotnet",
        name: ".NET",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("6.0", "mcr.microsoft.com/dotnet/sdk:6.0.425-alpine3.19", ALL_ARCHES),
            ("7.0", "mcr.microsoft.com/dotnet/sdk:7.0.410-alpine3.19", ALL_ARCHES),
            ("8.0", "mcr.microsoft.com/dotnet/sdk:8.0.402-alpine3.19", ALL_ARCHES),
            ("10", "mcr.microsoft.com/dotnet/sdk:10.0.102-alpine3.23", ALL_ARCHES),
            ("11", "mcr.microsoft.com/dotnet/sdk:11.0.101-alpine3.24", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "java",
        name: "Java",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("8.0", "eclipse-temurin:8-jdk-jammy", ALL_ARCHES),
            ("11.0", "eclipse-temurin:11-jdk-jammy", ALL_ARCHES),
            ("17.0", "eclipse-temurin:17-jdk-jammy", ALL_ARCHES),
            ("18.0", "eclipse-temurin:18-jdk-jammy", ALL_ARCHES),
            ("21.0", "eclipse-temurin:21-jdk-jammy", ALL_ARCHES),
            ("22", "eclipse-temurin:22-jdk-jammy", ALL_ARCHES),
            ("25", "eclipse-temurin:25-jdk-jammy", ALL_ARCHES),
            ("27", "eclipse-temurin:27-jdk-alpine", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "swift",
        name: "Swift",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("5.5", "swiftarm/swift:5.5.3-ubuntu-jammy", ALL_ARCHES),
            ("5.8", "swiftarm/swift:5.8.1-ubuntu-22.04", ALL_ARCHES),
            ("5.9", "swiftarm/swift:5.9.2-ubuntu-22.04", ALL_ARCHES),
            ("5.10", "swiftarm/swift:5.10-ubuntu-22.04", ALL_ARCHES),
            ("6.2", "swift:6.2.3-jammy", ALL_ARCHES),
        ],
    },
    RuntimeSpec {
        family: "kotlin",
        name: "Kotlin",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("1.6", "eclipse-temurin:18-jdk-alpine", ALL_ARCHES),
            ("1.8", "eclipse-temurin:19-jdk-alpine", ALL_ARCHES),
            ("1.9", "eclipse-temurin:19-jdk-alpine", ALL_ARCHES),
            ("2.0", "eclipse-temurin:22-jdk-alpine", ALL_ARCHES),
            ("2.3", "eclipse-temurin:25-jdk-alpine", ALL_ARCHES),
            ("2.5", "eclipse-temurin:25-jdk-alpine", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "cpp",
        name: "C++",
        start_command: "bash helpers/server.sh",
        versions: &[("17", "alpine:3.20.2", ALL_ARCHES), ("20", "alpine:3.20.2", ALL_ARCHES)],
    },
    RuntimeSpec {
        family: "bun",
        name: "Bun",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("1.0", "oven/bun:1.0.36-alpine", X86_ARM64),
            ("1.1", "oven/bun:1.1.29-alpine", X86_ARM64),
            ("1.2", "oven/bun:1.2.23-alpine", X86_ARM64),
            ("1.3", "oven/bun:1.3.8-alpine", X86_ARM64),
            ("1.4", "oven/bun:1.4.0-alpine", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "go",
        name: "Go",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("1.23", "golang:1.23.1-alpine3.20", X86_ARM64),
            ("1.24", "golang:1.24.12-alpine3.23", X86_ARM64),
            ("1.25", "golang:1.25.6-alpine3.23", X86_ARM64),
            ("1.26", "golang:1.26.0-alpine3.23", X86_ARM64),
            ("1.27", "golang:1.27.3-alpine3.24", X86_ARM64),
        ],
    },
    RuntimeSpec {
        family: "rust",
        name: "Rust",
        start_command: "bash helpers/server.sh",
        versions: &[("1.83", "rust:1.83.0-alpine3.21", X86_ARM64), ("1.99", "rust:1.99.1-alpine3.24", X86_ARM64)],
    },
    RuntimeSpec {
        family: "static",
        name: "Static",
        start_command: "bash helpers/server.sh",
        versions: &[("1", "joseluisq/static-web-server:2.33-alpine", X86_ARM64)],
    },
    RuntimeSpec {
        family: "flutter",
        name: "Flutter",
        start_command: "bash helpers/server.sh",
        versions: &[
            ("3.24", "ghcr.io/cirruslabs/flutter:3.24.5", X86_ARM64),
            ("3.27", "ghcr.io/cirruslabs/flutter:3.27.3", X86_ARM64),
            ("3.29", "ghcr.io/cirruslabs/flutter:3.29.1", X86_ARM64),
            ("3.32", "ghcr.io/cirruslabs/flutter:3.32.0", X86_ARM64),
            ("3.35", "ghcr.io/cirruslabs/flutter:3.35.7", X86_ARM64),
            ("3.38", "ghcr.io/cirruslabs/flutter:3.38.0", X86_ARM64),
            ("3.41", "ghcr.io/cirruslabs/flutter:3.41.0", X86_ARM64),
            ("3.44", "ghcr.io/adrianjagielak/flutter:3.44.0", X86_ARM64),
            ("3.47", "debian:12.15-slim", X86_ARM64),
        ],
    },
];

/// A runtime version as the runtime lists show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Runtime {
    pub key: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub base: &'static str,
    pub supports: &'static [Arch],
}

impl Runtime {
    /// The versions `arch` runs, in declaration order; every version when it is unknown.
    pub fn all(arch: Option<Arch>) -> impl Iterator<Item = Self> {
        CATALOG
            .iter()
            .flat_map(|spec| {
                spec.versions.iter().map(|&(version, base, supports)| Self {
                    key: spec.family,
                    name: spec.name,
                    version,
                    base,
                    supports,
                })
            })
            .filter(move |runtime| arch.is_none_or(|arch| runtime.supports.contains(&arch)))
    }

    pub fn id(&self) -> String {
        format!("{}-{}", self.key, self.version)
    }

    pub fn image(&self) -> String {
        format!("openruntimes/{}:v5-{}", self.key, self.version)
    }
}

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
            .flat_map(|spec| spec.versions.iter().map(move |(version, ..)| format!("{}-{version}", spec.family)))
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
        for &(ver, _, supports) in spec.versions {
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

/// `app/config/specifications.php`, smallest first.
pub const SPECIFICATIONS: &[Specification] = &[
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
