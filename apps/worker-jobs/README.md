# Jobs worker

Consumes the existing `v1-jobs` queue for orchestrator build callbacks. The worker applies function and site deployment logs, artifacts and build outcomes. The PHP callback endpoint continues to authenticate callbacks and publish the jobs.

The worker uses the existing database, cache, lock, storage, realtime and queue settings. The Docker image runs `worker-jobs` under the same queue name that the PHP ingress publishes to. Run one selected implementation for a given queue. The standard deployment selects PHP.

The shared Rust implementation is in [appwrite-jobs](../../crates/appwrite/jobs).
