//! What the worker measures. The names and buckets are the dashboards' contract.

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Counter, Histogram, Meter, UpDownCounter};

/// Bucket boundaries in seconds.
const JOB: &[f64] = &[1.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1200.0, 1800.0, 3600.0];
const PHASE: &[f64] = &[0.1, 0.5, 1.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];
const WAIT: &[f64] = &[1.0, 5.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0, 3600.0];

/// Bucket boundaries as a multiple of realtime.
const SPEED: &[f64] = &[0.1, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

pub struct Telemetry {
    pub wait: Histogram<f64>,
    pub inflight: UpDownCounter<i64>,
    pub jobs: Counter<u64>,
    pub job: Histogram<f64>,
    pub phase: Histogram<f64>,
    pub speed: Histogram<f64>,
    pub exits: Counter<u64>,
    pub captions: Counter<u64>,
}

impl Telemetry {
    pub fn new(meter: &Meter) -> Self {
        let histogram = |name: &'static str, unit: &'static str, description: &'static str, buckets: &[f64]| {
            meter
                .f64_histogram(name)
                .with_unit(unit)
                .with_description(description)
                .with_boundaries(buckets.to_vec())
                .build()
        };
        Self {
            wait: histogram(
                "worker.videos.queue.wait",
                "s",
                "Seconds a videos message waited before a worker picked it up",
                WAIT,
            ),
            inflight: meter
                .i64_up_down_counter("worker.videos.inflight")
                .with_description("Videos jobs currently running")
                .build(),
            jobs: meter.u64_counter("worker.videos.jobs").with_description("Videos jobs by action and outcome").build(),
            job: histogram("worker.videos.job.duration", "s", "Videos job duration", JOB),
            phase: histogram("worker.videos.phase.duration", "s", "Videos job phase duration", PHASE),
            speed: histogram("worker.videos.encode.speed", "1", "Encode speed as a multiple of realtime", SPEED),
            exits: meter
                .u64_counter("worker.videos.ffmpeg.exit")
                .with_description("Failed ffmpeg and ffprobe runs by purpose and exit code")
                .build(),
            captions: meter
                .u64_counter("worker.videos.captions.extracted")
                .with_description("Embedded caption tracks by extraction result")
                .build(),
        }
    }

    pub fn caption(&self, result: &'static str, codec: &str) {
        self.captions.add(1, &[KeyValue::new("result", result), KeyValue::new("codec", codec.to_owned())]);
    }
}
