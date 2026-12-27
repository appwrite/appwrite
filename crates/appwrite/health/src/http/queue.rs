//! What the queue routes share (`Health\Queue\Base`).

use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result};
use serde::Serialize;
use serde_json::{Value, json};
use utopia_validators::object::Integer;

pub(crate) mod failed {
    pub(crate) mod get;
}
pub(crate) mod videos {
    pub(crate) mod get;
}

const THRESHOLD: i64 = 5000;

#[derive(Serialize)]
pub(crate) struct HealthQueue {
    pub(crate) size: u64,
}

/// `new Integer(true)`, optional: a numeric string counts, and the action casts it to an integer.
pub(crate) struct Threshold;

impl Input for Threshold {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let validator = Integer { loose: true, ..Integer::default() };
        let value = context.optional(name, json!(THRESHOLD), &validator)?;
        Ok(match &value {
            Value::String(text) => text.trim().parse().unwrap_or_default(),
            value => value.as_i64().unwrap_or_default(),
        })
    }
}

impl Parameter for Threshold {
    fn metadata(&self) -> Value {
        json!({"default": THRESHOLD, "validator": "Integer", "loose": true, "optional": true})
    }
}

#[derive(Clone, Copy)]
struct Uncounted;

impl Reason for Uncounted {
    fn name(self) -> &'static str {
        "health-queue-broker"
    }

    fn message(self) -> &'static str {
        "The queue broker of this process cannot count jobs."
    }
}

/// `getSize($failed)` and `assertQueueThreshold()`: the size, refused once it reaches `threshold`.
pub(crate) async fn size(ctx: &mut ActionContext<'_>, queue: &str, threshold: i64, failed: bool) -> Result<u64> {
    let size = match ctx.queue_size(queue, failed).await {
        Ok(Some(size)) => size,
        Ok(None) => return Err(ctx.refuse(Uncounted)),
        Err(reason) => return Err(Error::internal(format!("Queue size of {queue}: {reason}"))),
    };
    if i64::try_from(size).unwrap_or(i64::MAX) >= threshold {
        let context = if failed { "failed jobs" } else { "jobs" };
        return Err(Error::with_message(
            ErrorType::HealthQueueSizeExceeded,
            format!("Queue {context} threshold hit. Current value is {size} and threshold is {threshold}."),
        ));
    }
    Ok(size)
}
