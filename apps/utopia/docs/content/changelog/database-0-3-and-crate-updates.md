---
title: Utopia crates move to the MIT licence
date: 2026-12-30
tag: Release
packages: abuse, async, auth, balancer, cache, cdn, circuit-breaker, clickhouse, client, compression, config, database, detector, dns, domains, dsn, emails, feed, geo, http, image, locale, lock, messaging, mongo, mqtt, pools, query, queue, schedule, smtp, span, storage, svg, system, telemetry, user-agent, validators, vcs, video
---

From these versions on, the crates are licensed under MIT. Earlier versions stay under BSD-3-Clause. `utopia-compression`, `utopia-database`, `utopia-domains`, `utopia-emails` and `utopia-geo` also carry the licences of the code and data they bundle. `utopia-php-std` keeps its licence for now.

42 Utopia crates have new versions on crates.io. 13 of them have breaking changes, either in their own API or because a type they expose comes from a crate that does.

- [`utopia-database`](/database) `0.3.0` opens adapters from a DSN and reports commit outcomes. Encrypted attributes are cached as they are stored. Related documents can be nested up to 32 levels in one write.
- [`utopia-queue`](/queue) `0.2.0` adds a Redis broker next to NATS, a publisher, and batch and concurrent consume.
- [`utopia-emails`](/emails) `0.2.0` adds a mailer with unsubscribe handling and transports for SMTP and five providers.
- [`utopia-dns`](/dns) `0.2.0` adds DNSSEC signing, a zone reader and EDNS.
- [`utopia-domains`](/domains) `0.1.1` adds registrar adapters for Name.com and OpenSRS.
- [`utopia-video`](/video) `0.2.0` adds encrypted packaging with Shaka Packager.
- [`utopia-client`](/client) `0.1.2` renames `HyperAdapter::retry_reused_reset` to `retry_reused`; the old name stays as a deprecated alias.
- [`utopia-auth`](/auth) `0.2.0`: RSA and P-256 keys and signatures use pure Rust crates instead of OpenSSL.
- [`utopia-storage`](/storage) `0.1.1` returns errors for failed or incomplete S3 multipart, copy and delete responses, and matches file extensions exactly.

`utopia-cache` `0.2.0` appears in the public API of `utopia-database` and `utopia-vcs`, so upgrade the crates you use together.
