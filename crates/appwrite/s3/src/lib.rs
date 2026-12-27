//! The S3 compatibility gateway (`src/Appwrite/Platform/Modules/S3`).
//!
//! Serves `/v1/s3` and `/v1/s3/*` in `Group::S3` (AWS Signature V4 auth,
//! S3 XML responses and errors, no `api`-group hooks). Reuses
//! `appwrite-storage`'s device, schema, format/MIME tables, validators and
//! bucket/file models.

use appwrite_core::platform::{Group, Labels, Module, Route};

pub mod auth;
pub mod base;
mod http;
pub mod requests;
pub mod xml;

/// The S3 gateway module.
pub struct S3;

pub(crate) const GROUPS: &[Group] = &[Group::S3];
pub(crate) const ALIASES: &[&str] = &["/v1/s3/*"];
pub(crate) const LABELS: Labels = Labels { any_origin: true, resource_type: Some("buckets"), ..Labels::NONE };

pub use http::ROUTES;

impl Module for S3 {
    fn name(&self) -> &'static str {
        "s3"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_cover_all_s3_methods_and_wildcard_alias() {
        let routes = S3.routes();
        let summary: Vec<(&str, &str, &[&str], &str)> =
            routes.iter().map(|r| (r.method().as_str(), r.path(), r.aliases(), r.name())).collect();
        assert_eq!(
            summary,
            [
                ("GET", "/v1/s3", ALIASES, "getS3"),
                ("PUT", "/v1/s3", ALIASES, "updateS3"),
                ("POST", "/v1/s3", ALIASES, "createS3"),
                ("DELETE", "/v1/s3", ALIASES, "deleteS3"),
            ]
        );
        for route in &routes {
            assert_eq!(route.groups(), [Group::S3]);
            assert!(route.labels().any_origin);
            assert_eq!(route.labels().resource_type, Some("buckets"));
            assert!(route.audit().is_none());
        }
    }
}
