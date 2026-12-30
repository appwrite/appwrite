# worker-videos

The `v1-videos` queue's worker in Rust: builds a video's thumbnail timeline, cuts its captions into WebVTT segments and encodes its HLS, DASH and CMAF renditions with ffmpeg. The ffmpeg code is the [utopia-video](../../crates/utopia/video) crate; this app holds what is Appwrite's: the project's rows and files, permissions, Realtime events and usage.

## Jobs

- **`timeline`:** probes the source, writes its duration and dimensions to the video, tiles it into sprite sheets with a WebVTT track, and extracts the embedded text subtitles as captions.
- **`caption`:** converts an uploaded SubRip or WebVTT file and cuts it into segments.
- **`rendition`:** encodes one profile, uploading each segment while ffmpeg writes the next. A rendition that is aborted or deleted meanwhile stops its ffmpeg.

A rendition whose row has `encryption` set (`cenc` on DASH, `cbcs` on CMAF) is encrypted for DRM: ffmpeg encodes it to a file in the workspace, and [Shaka Packager](https://github.com/shaka-project/shaka-packager) cuts and encrypts that. The key is the video's, one for each scheme, in `videosDrmKeys`; the worker makes it the first time a rendition needs it and stores it as the API's `encrypt` filter does. What a manifest has to name (the key ID and each DRM system's signalling) is written to the rendition's `metadata.protection`. The worker starts without `packager` on the path, and then only the renditions that have to be encrypted fail.

ffmpeg reads the source from the uploads volume, or from object storage through a presigned URL. A file encrypted in segments is read from the API with a short-lived key, range by range; other encrypted or compressed files are decoded into the workspace first.

## Build and test

```sh
cargo build --manifest-path apps/worker-videos/Cargo.toml
cargo test --manifest-path apps/worker-videos/Cargo.toml
cargo test --manifest-path apps/worker-videos/Cargo.toml -- --ignored # needs ffmpeg and Shaka Packager
```

## Configuration

Reads environment variables (over an optional YAML config file passed as the first argument):

| Environment variable | YAML path | Default | Purpose |
|---|---|---|---|
| `_APP_VIDEOS_QUEUE_NAME` / `_APP_QUEUE_NAME` | `queue.videos` / `queue.name` | `v1-videos` | Queue consumed |
| `_APP_STATS_USAGE_QUEUE_NAME` | `queue.usage` | `v1-stats-usage` | Queue usage is published to |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | `_APP_REDIS_*` | Shared queue connections, `name=dsn[,name=dsn]` |
| `_APP_CONNECTIONS_QUEUE_VIDEOS` / `_APP_CONNECTIONS_QUEUE_STATS_USAGE` | `queue.videos_dsn` / `queue.usage_dsn` | the shared one | `nats://` or `redis://` DSN, or a shared connection's name |
| `_APP_QUEUE_ADAPTER_VIDEOS` | `queue.adapter` | unset | `kubernetes` exits once the queue is empty, for a pod started per message; otherwise the worker waits for more |
| `_APP_WORKER_MAX_COROUTINES` | `worker.concurrency` | `1` | Jobs run at once (`1..=512`) |
| `_APP_VIDEOS_ENCODE_TIMEOUT` | `videos.encode_timeout` | `21600` | Seconds one ffmpeg run may take at most; `0` disables the limit |
| `_APP_VIDEOS_THREADS` | `videos.threads` | `4` | ffmpeg threads per job |
| `_APP_VIDEOS_PRESET` | `videos.preset` | `faster` | x264 and x265 preset |
| `_APP_VIDEOS_SPECIFICATION` | `videos.specification` | `s-4vcpu-4gb` | The size an encode is billed as at most |
| `_APP_MIGRATION_HOST` | `videos.api_host` | `""` | Host the API answers on from inside the network |
| `_APP_USAGE_STATS` | `usage.stats` | `enabled` | `disabled` publishes no usage |
| `_APP_SIGNING_KEY_V*` / `_APP_SIGNING_KEY_CURRENT` | env-only / `signing.current` | `1` | Signs the short-lived key a source is read with |
| `_APP_OPENSSL_KEY_V*` / `_APP_OPENSSL_KEY_CURRENT` | env-only / `openssl.current` | `1` | Opens encrypted files, and stores a video's content keys |
| `_APP_CONNECTIONS_CACHE` / `_APP_CONNECTIONS_PUBSUB` | `cache.dsn` / `pubsub.dsn` | `_APP_REDIS_*` | Redis for the document cache and Realtime (`none://` disables) |
| `_APP_REDIS_HOST` / `_APP_REDIS_PORT` / `_APP_REDIS_USER` / `_APP_REDIS_PASS` | `redis.*` (`_APP_REDIS_PASS` env-only) | `redis:6379` | Fallback for queue, cache and Realtime |
| `_APP_CONNECTIONS_DB_CONSOLE` / `_APP_CONNECTIONS_DB_PROJECT` | `database.console_dsn` / `database.project_dsn` | `_APP_DB_*` | Platform database and project shards |
| `_APP_DATABASE_SHARED_TABLES` / `_APP_DATABASE_MIGRATION_MAPPING` / `_APP_DATABASE_PLATFORM_NAMESPACE` | `database.*` | | As on the API |
| `_APP_STORAGE_*` / `_APP_CONNECTIONS_STORAGE` | `storage.*` (secrets env-only) | `local` | Storage device, as on the API |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | unset | OTLP HTTP endpoint for the `worker.videos.*` metrics |
| `_APP_LOGGING_CONFIG` | `logging.config` | unset | Sentry DSN |
