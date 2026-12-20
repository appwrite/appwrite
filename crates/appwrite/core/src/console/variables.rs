//! The public Console variables contract. Adapter capabilities belong to the
//! selected project database, which can differ from the server default.
use crate::config::{Config, env_int};
use serde::Serialize;
use utopia_database::adapter::Feature;
use utopia_database::{Adapter, Capability};
use utopia_domains::Domain;
use utopia_query::schema::ColumnType;
use utopia_system::{env, env_or, env_raw};
use utopia_validators::{IpType, ip_str};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DatabaseSupport {
    support_for_attributes: bool,
    support_for_relationships: bool,
    support_for_operators: bool,
    support_for_spatials: bool,
    support_for_aggregations: bool,
    support_for_joins: bool,
    support_for_spatial_index_null: bool,
    support_for_fulltext_wildcard: bool,
    support_for_multiple_fulltext_indexes: bool,
    support_for_trigram_index: bool,
    support_for_attribute_resizing: bool,
    support_for_schemas: bool,
    max_index_length: i64,
    support_for_integer_ids: bool,
}

impl DatabaseSupport {
    fn from_adapter(adapter: &dyn Adapter) -> Self {
        let limits = adapter.limits();
        Self {
            support_for_attributes: adapter.supports(Capability::DefinedAttributes),
            support_for_relationships: adapter.has_feature(Feature::Relationships),
            support_for_operators: adapter.supports(Capability::Operators),
            support_for_spatials: adapter.has_feature(Feature::Spatial),
            support_for_aggregations: adapter.supports(Capability::Aggregations),
            support_for_joins: adapter.supports(Capability::Joins),
            support_for_spatial_index_null: adapter.supports(Capability::IndexSpatialNull),
            support_for_fulltext_wildcard: adapter.supports(Capability::IndexFulltextWildcard),
            support_for_multiple_fulltext_indexes: adapter.supports(Capability::IndexFulltextMultiple),
            support_for_trigram_index: adapter.supports(Capability::IndexTrigram),
            support_for_attribute_resizing: adapter.supports(Capability::AttributeResizing),
            support_for_schemas: adapter.supports(Capability::Schemas),
            max_index_length: limits.index_length,
            support_for_integer_ids: limits.id_type == ColumnType::Integer,
        }
    }
}

#[derive(Serialize)]
pub struct Settings {
    #[serde(rename = "_APP_DOMAIN_TARGET_CNAME")]
    domain_target_cname: String,
    #[serde(rename = "_APP_DOMAIN_TARGET_A")]
    domain_target_a: String,
    #[serde(rename = "_APP_COMPUTE_BUILD_TIMEOUT")]
    compute_build_timeout: i64,
    #[serde(rename = "_APP_DOMAIN_TARGET_AAAA")]
    domain_target_aaaa: String,
    #[serde(rename = "_APP_DOMAIN_TARGET_CAA")]
    domain_target_caa: String,
    #[serde(rename = "_APP_STORAGE_LIMIT")]
    storage_limit: i64,
    #[serde(rename = "_APP_COMPUTE_SIZE_LIMIT")]
    compute_size_limit: i64,
    #[serde(rename = "_APP_USAGE_STATS")]
    usage_stats: String,
    #[serde(rename = "_APP_VCS_ENABLED")]
    vcs_enabled: bool,
    #[serde(rename = "_APP_VCS_PROVIDERS")]
    vcs_providers: Vec<&'static str>,
    #[serde(rename = "_APP_VCS_PROVIDERS_WITH_REPOSITORY_CREATION")]
    vcs_providers_with_repository_creation: Vec<&'static str>,
    #[serde(rename = "_APP_VCS_PROVIDERS_WITH_PUBLIC_REPOSITORIES")]
    vcs_providers_with_public_repositories: Vec<&'static str>,
    #[serde(rename = "_APP_DOMAIN_ENABLED")]
    domain_enabled: bool,
    #[serde(rename = "_APP_REVIEWS_ENABLED")]
    reviews_enabled: bool,
    #[serde(rename = "_APP_DOMAIN_SITES")]
    domain_sites: String,
    #[serde(rename = "_APP_DOMAIN_FUNCTIONS")]
    domain_functions: String,
    #[serde(rename = "_APP_OPTIONS_FORCE_HTTPS")]
    options_force_https: String,
    #[serde(rename = "_APP_DOMAINS_NAMESERVERS")]
    domains_nameservers: String,
    #[serde(rename = "_APP_DB_ADAPTER")]
    db_adapter: String,
}

#[derive(Serialize)]
pub struct Variables<'a> {
    #[serde(flatten)]
    settings: &'a Settings,
    #[serde(flatten)]
    database: DatabaseSupport,
}

impl Settings {
    pub fn response(&self, adapter: &dyn Adapter) -> Variables<'_> {
        Variables { settings: self, database: DatabaseSupport::from_adapter(adapter) }
    }

    pub(crate) fn load(config: &Config) -> Option<Self> {
        // A missing feature list leaves this route on PHP. An empty list means no integrations.
        let enabled = env_raw("_APP_CONSOLE_FEATURES")?;
        let domain_target_cname = env("_APP_DOMAIN_TARGET_CNAME").unwrap_or_default();
        let domain_target_a = env_or("_APP_DOMAIN_TARGET_A", "").split(',').next().unwrap_or_default().to_owned();
        let domain_target_aaaa = env("_APP_DOMAIN_TARGET_AAAA").unwrap_or_default();
        let cname = Domain::new(&domain_target_cname).ok()?;
        let domain_enabled = (!domain_target_cname.is_empty() && cname.is_known() && !cname.is_test())
            || ip_str(domain_target_a.as_bytes(), IpType::V4)
            || ip_str(domain_target_aaaa.as_bytes(), IpType::V6);
        let domain_target_caa =
            env("_APP_DOMAIN_TARGET_CAA").map(|issuer| format!(r#"0 issue "{issuer}""#)).unwrap_or_default();

        let features = enabled.split_ascii_whitespace().collect::<Vec<_>>();
        let mut vcs_providers = Vec::new();
        let mut vcs_providers_with_repository_creation = Vec::new();
        let mut vcs_providers_with_public_repositories = Vec::new();
        for provider in ["github", "gitea", "gitlab", "origin", "entire", "bitbucket"] {
            if features.contains(&provider) {
                vcs_providers.push(provider);
                if provider != "origin" {
                    vcs_providers_with_repository_creation.push(provider);
                }
                if !matches!(provider, "origin" | "entire") {
                    vcs_providers_with_public_repositories.push(provider);
                }
            }
        }

        Some(Self {
            domain_target_cname,
            domain_target_a,
            compute_build_timeout: env_int("_APP_COMPUTE_BUILD_TIMEOUT", 0),
            domain_target_aaaa,
            domain_target_caa,
            storage_limit: env_int("_APP_STORAGE_LIMIT", 0),
            compute_size_limit: env_int("_APP_COMPUTE_SIZE_LIMIT", 0),
            usage_stats: env_or("_APP_USAGE_STATS", "enabled").into_owned(),
            vcs_enabled: !vcs_providers.is_empty(),
            vcs_providers,
            vcs_providers_with_repository_creation,
            vcs_providers_with_public_repositories,
            domain_enabled,
            reviews_enabled: features.contains(&"reviews"),
            domain_sites: config.platform.get("sitesDomain")?.as_str()?.to_owned(),
            domain_functions: config.platform.get("functionsDomain")?.as_str()?.to_owned(),
            options_force_https: env("_APP_OPTIONS_FORCE_HTTPS").unwrap_or_default(),
            domains_nameservers: env("_APP_DOMAINS_NAMESERVERS").unwrap_or_default(),
            db_adapter: env_or("_APP_DB_ADAPTER", "mariadb").into_owned(),
        })
    }
}
