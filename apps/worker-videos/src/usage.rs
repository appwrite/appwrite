//! What an encode is billed as (`Appwrite\Usage\Video`).

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use utopia_queue::Publisher;

use crate::db::Project;

/// The catalog row an unknown `_APP_VIDEOS_SPECIFICATION` stands for.
const FALLBACK: &str = "s-4vcpu-4gb";

/// Where usage messages go.
#[async_trait]
pub trait Usage: Send + Sync {
    async fn publish(&self, message: &Value) -> Result<(), String>;
}

/// The usage queue; without a publisher usage is not counted.
pub struct Queue {
    pub publisher: Option<Arc<Publisher>>,
    pub name: String,
}

#[async_trait]
impl Usage for Queue {
    async fn publish(&self, message: &Value) -> Result<(), String> {
        match &self.publisher {
            Some(publisher) => {
                publisher.publish(&self.name, message).await.map(|_| ()).map_err(|error| error.to_string())
            }
            None => Ok(()),
        }
    }
}

/// The size of the worker an encode ran on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    /// Megabytes.
    pub memory: i64,
    pub cpus: f64,
}

impl Size {
    /// The smaller of the container's size and the catalog's `slug`, so that a worker without limits
    /// does not bill its host.
    pub fn billed(self, slug: &str) -> Self {
        let mut cap = appwrite_runtimes::specification(slug);
        if cap.slug != slug {
            cap = appwrite_runtimes::specification(FALLBACK);
        }
        Self { memory: self.memory.min(cap.memory), cpus: self.cpus.min(cap.cpus) }
    }
}

/// A rendition that settled. Anything but `ready` counts as failed, so that the two add up to all.
pub struct Encode<'a> {
    pub video_internal_id: &'a str,
    pub ready: bool,
    pub bytes: u64,
    pub milliseconds: u64,
    pub size: Size,
}

impl Encode<'_> {
    /// The message for the usage queue. `executions.mbSeconds` is the counter functions and sites use,
    /// told apart by `service`.
    #[expect(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "as PHP computes it")]
    pub fn message(&self, project: &Project) -> Value {
        let mb_seconds = (self.size.memory as f64 * (self.milliseconds as f64 / 1000.0) * self.size.cpus) as i64;
        let metric = |key: &str, value: Value| {
            json!({
                "key": key,
                "value": value,
                "service": "videos",
                "resourceType": "video",
                "resourceInternalId": self.video_internal_id,
            })
        };
        json!({
            "project": {"$id": project.id, "$sequence": project.sequence, "database": project.database},
            "metrics": [
                metric(if self.ready { "renditions.success" } else { "renditions.failed" }, json!(1)),
                metric("renditions", json!(1)),
                // Not counted from here: the stats job sums each rendition's stored size instead.
                metric("videos.storage", json!(self.bytes)),
                metric("renditions.compute", json!(self.milliseconds)),
                metric("executions.mbSeconds", json!(mb_seconds)),
            ],
            "reduce": [],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(encode: &Encode<'_>) -> Vec<(String, i64)> {
        let message = encode.message(&Project { id: "p1".into(), ..Project::default() });
        let metrics = message["metrics"].as_array().unwrap();
        assert!(metrics.iter().all(|metric| metric["service"] == "videos" && metric["resourceType"] == "video"));
        metrics
            .iter()
            .map(|metric| (metric["key"].as_str().unwrap().to_owned(), metric["value"].as_i64().unwrap()))
            .collect()
    }

    #[test]
    fn an_encode_is_counted_and_billed() {
        let size = Size { memory: 2048, cpus: 1.5 };
        let encode = Encode { video_internal_id: "3", ready: true, bytes: 900, milliseconds: 2500, size };
        assert_eq!(
            values(&encode),
            [
                ("renditions.success".to_owned(), 1),
                ("renditions".to_owned(), 1),
                ("videos.storage".to_owned(), 900),
                ("renditions.compute".to_owned(), 2500),
                ("executions.mbSeconds".to_owned(), 7680),
            ]
        );
        assert_eq!(values(&Encode { ready: false, ..encode })[0].0, "renditions.failed");
    }

    #[test]
    fn a_worker_is_billed_no_larger_than_its_specification() {
        let host = Size { memory: 65536, cpus: 32.0 };
        assert_eq!(host.billed("s-2vcpu-2gb"), Size { memory: 2048, cpus: 2.0 });
        assert_eq!(host.billed("unknown"), Size { memory: 4096, cpus: 4.0 });
        let small = Size { memory: 512, cpus: 0.5 };
        assert_eq!(small.billed("s-4vcpu-4gb"), small);
    }
}
