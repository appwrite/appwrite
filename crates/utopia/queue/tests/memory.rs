//! What a batching worker keeps in memory while its batch fills, against a real JetStream server.
//! Its own test binary, because it counts every allocation the process makes.
//!
//! ```sh
//! docker run -d --rm -p 4222:4222 nats:2.12-alpine --jetstream
//! NATS_URL=nats://127.0.0.1:4222 cargo test -p utopia-queue --test memory -- --ignored
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

use async_nats::jetstream::{self, Context};
use utopia_queue::{Batch, Batches, Delivery, Failure, Flushed, Provision, Worker};

/// Bytes the process holds.
static HELD: AtomicIsize = AtomicIsize::new(0);

struct Counting;

// SAFETY: every call goes to `System` unchanged; counting the bytes does not touch the allocation.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        HELD.fetch_add(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: `layout` meets `GlobalAlloc::alloc`'s contract, which the caller upholds and `System` shares.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: `ptr` came from `alloc` above, so from `System.alloc` with this `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const MESSAGES: usize = 20;

/// An envelope whose payload is thousands of small objects: a few tens of KB on the wire, many
/// times that once parsed, as a usage message with its events is.
fn body(queue: &str) -> String {
    let events = (0..2_000).map(|n| format!(r#"{{"key":"metric.{n}","value":1}}"#)).collect::<Vec<_>>();
    format!(r#"{{"pid":"0","queue":"{queue}","timestamp":0,"payload":{{"events":[{}]}}}}"#, events.join(","))
}

/// Counts what it takes in and, when written, the bytes the process holds.
struct Holding<'a> {
    added: usize,
    held: &'a AtomicIsize,
}

impl Batch for Holding<'_> {
    fn add(&mut self, _: &Delivery) -> Result<(), Failure> {
        self.added += 1;
        Ok(())
    }

    fn full(&self) -> bool {
        self.added == MESSAGES
    }

    async fn flush(self) -> Flushed {
        self.held.store(HELD.load(Ordering::Relaxed), Ordering::Relaxed);
        Ok(Vec::new())
    }
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_batch_does_not_hold_the_payloads_it_has_taken_in() {
    let js: Context = jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap());
    let queue = format!("memory-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;
    let provision = Provision { ack_wait: Duration::from_secs(30), ..Default::default() };
    let worker = Worker::join(js.clone(), &queue, &provision).await.unwrap();
    let body = body(&queue);
    for _ in 0..MESSAGES {
        js.publish(format!("q.{queue}.normal"), body.clone().into()).await.unwrap().await.unwrap();
    }

    // What one payload takes once parsed.
    let before = HELD.load(Ordering::Relaxed);
    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
    let one = HELD.load(Ordering::Relaxed) - before;
    drop(parsed);

    let at_flush = AtomicIsize::new(0);
    let before = HELD.load(Ordering::Relaxed);
    let batches = Batches { linger: Duration::from_secs(5), size: MESSAGES };
    let stop = async {
        while at_flush.load(Ordering::Relaxed) == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    worker.consume_batch(batches, stop, || Holding { added: 0, held: &at_flush }).await.unwrap();
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;

    // The raw messages stay until they are acknowledged; their parsed payloads need not.
    let held = at_flush.load(Ordering::Relaxed) - before;
    assert!(
        held < one * MESSAGES as isize / 2,
        "{held} bytes held at the write; {MESSAGES} parsed payloads take {}",
        one * MESSAGES as isize
    );
}
