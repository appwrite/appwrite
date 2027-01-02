---
title: Client can repeat a request on a reset connection
date: 2026-12-16
tag: Release
packages: async, client
---

`utopia-client` and `utopia-async` are at `0.1.1`.

- [`utopia-client`](/client) adds `retry_reused_reset`: a request you mark as safe to repeat is sent once more when a reused connection is reset before the response starts.
- [`utopia-async`](/async) adds `Io::with_metadata`, which attaches connection details to a TCP stream for hyper.
