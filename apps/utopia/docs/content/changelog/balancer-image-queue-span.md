---
title: Balancer, Image, Queue and Span on crates.io
date: 2026-11-27
tag: Release
packages: balancer, image, queue, span
---

Four more Utopia crates are published to crates.io.

- [`utopia-balancer`](/balancer) `0.1.0` chooses between endpoints: options with state, filters, and the First, Last, Random and RoundRobin algorithms.
- [`utopia-image`](/image) `0.1.0` decodes, crops, rotates and decorates an image, then encodes it to JPEG, PNG, GIF, WebP or AVIF.
- [`utopia-span`](/span) `0.1.0` traces tasks with W3C trace context and exports to stdout, a terminal or Sentry.
- [`utopia-queue`](/queue) `0.1.1` consumes the same NATS JetStream queues as `utopia-php/queue`, and records the same OpenTelemetry metrics, so Rust and PHP workers on one queue add to the same series.
