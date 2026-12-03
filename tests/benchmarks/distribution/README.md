# Distribution lease benchmark

`leases.js` load tests the routes a macOS runner agent calls, with k6 playing a fleet of runners:

| Scenario | Executor | One iteration |
| --- | --- | --- |
| `claims` | `constant-arrival-rate` | Claim a lease (`POST /distribution/runners/:runnerId/leases`), extend it (`PATCH …/leases/:leaseId`), then hand it back (`PATCH …/leases/:leaseId/status` with `queued`) so the runner is free for its next claim |
| `logs` | `constant-arrival-rate` | Post one batch of 256 `log` events (`POST …/leases/:leaseId/events`) to a lease held for the whole run, extending it every 100 seconds |

`setup()` enrols the runners with the enrolment secret and claims one lease per `logs` lease. `teardown()` cancels every seeded build and sends each runner's `offline` heartbeat.

## Metrics

| Metric | Meaning |
| --- | --- |
| `distribution_claim_duration` | Claim round trip, whether it handed out a lease or not |
| `distribution_events_duration` | Round trip of one 256-event batch. It measures validation and queueing only, not the worker writing the logs |
| `distribution_claim_leases` | Claims that handed out a lease (201) |
| `distribution_claim_conflicts` | Claims answered 204: the runner was at capacity, lost every compare-and-set to another runner, or no queued lease matched its labels |
| `http_req_failed` | Threshold: below 5% |

Every request carries a `name` tag (`claim`, `extend`, `requeue`, `events`, `logs.extend`, `setup.*`, `teardown.*`) for per-route numbers in `http_req_duration`.

## Seed

Leases are queued only for iOS builds, which need a Gitea installation and an imported signing identity, so the e2e class `tests/e2e/Services/Distribution/BenchmarkSeedTest.php` seeds them. It skips unless `_APP_E2E_BENCHMARK_SEED` names the file to write. It creates a project and key, then one app, Gitea repository and iOS target per Xcode label, then the builds, round robin over the targets, and waits until every build has queued its lease.

With the stack up (`docker compose --profile gitea up -d --wait`, `_APP_DISTRIBUTION=enabled` and `_APP_DISTRIBUTION_RUNNER_SECRET` set):

```sh
docker compose exec -e _APP_E2E_BENCHMARK_SEED=/tmp/k6-seed.json -e _APP_E2E_BENCHMARK_TARGETS=4 -e _APP_E2E_BENCHMARK_BUILDS=120 appwrite test tests/e2e/Services/Distribution/BenchmarkSeedTest.php
docker compose cp appwrite:/tmp/k6-seed.json ./k6-seed.json
```

The seed holds the project key and the runner enrolment secret: keep it out of the repository.

Start k6 within five minutes of seeding (`Runners::SEEN`): a lease queued longer than that while no runner with its labels has been seen fails its build.

## Run

```sh
docker run --rm --network appwrite \
  -v "$PWD/tests/benchmarks:/scripts" -v "$PWD:/out" \
  -e APPWRITE_ENDPOINT=http://appwrite/v1 \
  -e APPWRITE_DISTRIBUTION_SEED=/out/k6-seed.json \
  grafana/k6:0.53.0 run --summary-export=/out/k6-summary.json /scripts/distribution/leases.js
```

`APPWRITE_ENDPOINT` defaults to the seed's endpoint. Every call goes to it, including the lease calls a real agent sends to `lease.endpoint`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `APPWRITE_DISTRIBUTION_SEED` | none | Path of the seed JSON |
| `APPWRITE_DISTRIBUTION_RUNNERS` | `8` | Runners in the `claims` scenario, each with one seeded label; at least the number of labels |
| `APPWRITE_DISTRIBUTION_RUNNER_CAPACITY` | `2` | Capacity of those runners |
| `APPWRITE_DISTRIBUTION_CLAIM_RATE` | `5` | Claim iterations per second |
| `APPWRITE_DISTRIBUTION_LOG_LEASES` | `4` | Leases held by the `logs` scenario, one runner each |
| `APPWRITE_DISTRIBUTION_LOG_RATE` | `2` | Event batches per second |
| `APPWRITE_DISTRIBUTION_LOG_LINES` | `4` | Lines per log event, about 100 bytes each |
| `APPWRITE_BENCHMARK_VUS` | `10` | Pre-allocated VUs per scenario |
| `APPWRITE_BENCHMARK_MAX_VUS` | `5 × VUS` | VU ceiling per scenario |
| `APPWRITE_BENCHMARK_DURATION` | `1m` | Duration of each scenario |

## Sizing

Handing a lease back spends one of the build's attempts (`Builds::MAX_ATTEMPTS` = 3), and the worker queues the next attempt asynchronously. The seed therefore lasts for about `3 × builds − log leases` handed-out claims. Once it runs dry, or while the worker lags behind the hand-backs, claims answer 204 and `distribution_claim_conflicts` grows: seed at least `claim rate × duration ÷ 3` builds to measure claims that hand out leases.

Each event batch queues 256 worker messages, so a high `APPWRITE_DISTRIBUTION_LOG_RATE` also delays the hand-back reconciles in the same queue.
