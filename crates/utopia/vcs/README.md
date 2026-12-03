# Utopia VCS

> [!IMPORTANT]
> This repository is a read-only mirror of [`crates/utopia/vcs`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/vcs) in [appwrite/appwrite](https://github.com/appwrite/appwrite). Development happens there — please open issues and pull requests against appwrite/appwrite.

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Version control system adapters: GitHub, GitLab, Gitea, Forgejo, Gogs, Bitbucket, Origin and Entire: repositories, branches, tags, files, commits, pull requests, comments, statuses and check runs, webhook parsing and signature validation, app installation tokens, and pure-Rust Git Smart HTTP writes.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-vcs = { git = "https://github.com/utopia-rs/vcs" }
```

# Getting started

`utopia-vcs` talks to Git providers (GitHub, GitLab, Gitea, Forgejo, Gogs, Bitbucket, Origin and Entire) through one contract: the `Adapter` and `Git` traits. An adapter reads and writes repositories, branches, files, commits, pull requests, comments, statuses and check runs over provider REST APIs and pure-Rust Git Smart HTTP, and parses webhook deliveries into events and checks their signatures. Payload-shaped results are `php_std::Value` arrays, key for key what the PHP library returns.

## Read a webhook delivery

Check the delivery's signature with the secret the webhook was created with, then turn the payload into events. Neither step reaches the provider.

```rust
use std::sync::Arc;
use utopia_cache::{Cache, None as NoCache};
use utopia_vcs::{Adapter, Gitea};

let gitea = Gitea::new(Arc::new(Cache::from_dyn(Arc::new(NoCache))));
let payload = br#"{"ref":"refs/heads/main","after":"def456","created":false,"deleted":false,
    "repository":{"id":123,"name":"website","full_name":"acme/website","html_url":"https://gitea.example.com/acme/website","owner":{"login":"acme"}},
    "sender":{"login":"ada"},"head_commit":{"id":"def456","message":"Fix","url":"https://gitea.example.com/acme/website/commit/def456","author":{"name":"Ada","email":"ada@example.com"}},
    "commits":[{"id":"def456","added":["a.txt"],"removed":[],"modified":[]}]}"#;

// x-gitea-signature: the hex HMAC-SHA256 of the body
let signature = b"not-the-signature";
assert!(!gitea.validate_webhook_event(payload, signature, b"webhook-secret"));

let events = gitea.events("push", payload).expect("a push payload");
let event = php_std::json::encode(&events[0], php_std::json::Flags::NONE, 512).unwrap();
assert!(event.contains(r#""branch":"main""#));
```

## Push files over pure-Rust Git Smart HTTP

Write files, create branches, or tag commits directly over Git Smart HTTP without spawning a `git` subprocess:

```rust
use utopia_vcs::smart_http::{FileEntry, SmartHttpRemote, http_client, push_files};

let client = http_client();
let remote = SmartHttpRemote::basic_auth("https://gitea.example.com/acme/website.git", "acme", "token");
let file = FileEntry {
    path: vec!["apps".into(), "web".into(), "README.md".into()],
    mode: 0o100644,
    content: b"hello\n".to_vec(),
};
let sha = push_files(&client, &remote, "main", None, "", &[file], "Initial commit", "Appwrite", "bot@appwrite.io").await?;
println!("{sha}");
```

## Authenticate a GitHub App

`initialize` signs an RS256 app JWT with the app's private key (PEM, base64 PEM or PEM with escaped newlines) and exchanges it for an installation token, cached under the installation id. Both runtimes read each other's cache entries.

```rust
use std::sync::Arc;
use utopia_cache::{Cache, Memory};
use utopia_vcs::{Adapter, Git, GitHub};

let mut github = GitHub::new(Arc::new(Cache::from_dyn(Arc::new(Memory::new()))));
github.initialize("12345678", private_key, Some("123456"), None, None).await?;

let owner = github.owner_name("12345678", None).await?;
let branches = github.list_branches(&owner, "website").await?;
let latest = github.latest_commit(&owner, "website", "main").await?;
```

## Report a build as a check run

`CheckRun` carries `createCheckRun()`'s named parameters; `CheckRun::new` starts one queued.

```rust
use utopia_vcs::{Adapter, CheckRun, Git, GitHub};

let mut run = CheckRun::new("appwrite/build");
run.status = "in_progress".into();
let created = github.create_check_run("acme", "website", sha, &run).await?;

let mut done = CheckRun::new("appwrite/build");
done.status = "completed".into();
done.conclusion = "success".into();
done.title = "Build".into();
done.summary = "Deployed".into();
let id = php_std::json::encode(&created, php_std::json::Flags::NONE, 512).unwrap_or_default();
```

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/vcs`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/vcs). Run these commands from a checkout of it. The [contributing guide](https://utopia-docs.appwrite.network/contributing) covers each step.

### Test

```bash
cargo test -p utopia-vcs
cargo clippy -p utopia-vcs --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

Replay the results PHP recorded for every case against Rust, without PHP:

```bash
COMPAT_SERVICES=1 COMPAT_LIB=vcs cargo test -p compat
```

Without `COMPAT_SERVICES=1` the cases that need a service are skipped.

Run every case on both runtimes, fuzz both with generated inputs, then run the whole conversion check. These need the dev stack (`docker compose up -d`):

```bash
tests/compat/vcs/services.sh up
bin/compat run vcs
bin/compat fuzz vcs
bin/compat check vcs
```

### Benchmark

```bash
bin/compat bench vcs
```

This times every benchmark on PHP and on a release build of Rust, both in containers on the dev stack. It fails if Rust is slower. Add `--write` to record the run in [`tests/compat/vcs/bench.json`](https://github.com/appwrite/appwrite/blob/main/tests/compat/vcs/bench.json). Run it on a quiet machine, one library at a time.

## License

BSD-3-Clause. See [LICENSE](LICENSE).
