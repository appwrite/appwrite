# `worker-builds`

The Rust worker for the `v1-builds` queue (`Appwrite\Platform\Modules\Functions\Workers\Builds`).

## What it does

- **Template-into-repo pushes**: downloads public GitHub template tarballs from `codeload.github.com`, discovers remote branch refs over Git Smart HTTP (`info/refs?service=git-receive-pack`), performs a shallow tree-only fetch (`depth=1`, `filter=blob:none`) if the branch exists, merges template files in memory with `--safe-links` & `Directory` confinement, packs only the new objects into a v2 Git packfile, pushes via `POST /git-receive-pack`, and submits the build to OpenRuntimes `jobs-service`.
- **Entire VCS builds**: downloads repository files via Entire's HTTP data-plane API (`/tree?recursive=true` + bounded-parallel `/raw`), packs a flat `.tar.gz`, uploads via `utopia-storage`, and submits to `jobs-service`.
- **100% pure Rust / distroless**: requires no `git`, `rsync`, `tar`, `sh`, or OpenSSL shared libraries, shipping directly inside `gcr.io/distroless/static-debian12`.

Self-hosted Appwrite runs it as `appwrite-worker-builds`, in both topologies. The PHP worker stays registered for Cloud until Cloud switches to this image.

## Building and testing

```bash
cargo test --manifest-path apps/worker-builds/Cargo.toml
cargo build --release --locked --manifest-path apps/worker-builds/Cargo.toml
```
