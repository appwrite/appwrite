---
title: Database 0.3.0 and updates to 36 more crates
date: 2026-12-30
tag: Release
packages: abuse, async, auth, balancer, cache, cdn, circuit-breaker, clickhouse, client, compression, config, database, detector, dns, domains, dsn, emails, feed, geo, http, image, messaging, mongo, pools, query, queue, schedule, smtp, span, storage, system, telemetry, validators, vcs, video
---

37 Utopia crates have new versions on crates.io. 20 of them have breaking changes, either in their own API or because a type they expose comes from a crate that does.

- [`utopia-database`](/database) `0.3.0` opens adapters from a DSN and reports commit outcomes.
- [`utopia-queue`](/queue) `0.2.0` adds a Redis broker next to NATS, a publisher, and batch and concurrent consume.
- [`utopia-emails`](/emails) `0.2.0` adds a mailer with unsubscribe handling and transports for SMTP and five providers.
- [`utopia-dns`](/dns) `0.2.0` adds DNSSEC signing, a zone reader and EDNS.
- [`utopia-domains`](/domains) `0.1.1` adds registrar adapters for Name.com and OpenSRS.
- [`utopia-video`](/video) `0.2.0` adds encrypted packaging with Shaka Packager.
- [`utopia-client`](/client) `0.2.0` renames `HyperAdapter::retry_reused_reset` to `retry_reused`.

`utopia-client` `0.2.0` and `utopia-cache` `0.2.0` appear in the public API of other crates, so upgrade the crates you use together.
