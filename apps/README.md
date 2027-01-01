# Apps

Deployable applications that live in this repository but are not part of the PHP server. Each app has its own runtime, dependencies, Docker image, and release cadence.

| App                | What it is                                                 | Image          |
| ------------------ | ---------------------------------------------------------- | -------------- |
| [console](console) | The Appwrite Console and appwrite.io, Bun + TanStack Start | `appwrite/new` |
| [utopia/docs](utopia/docs) | API documentation of the Rust Utopia crates, Bun + TanStack Start | local tool |
| [task-schedule-maintenance](task-schedule-maintenance) | The maintenance scheduler of every project, Rust | `appwrite/appwrite:<version>-task-schedule-maintenance` |
| [task-schedule-alerts](task-schedule-alerts) | The `v1-alerts` monitor & escalation scheduler, Rust | `appwrite/appwrite:<version>-task-schedule-alerts` |
| [task-schedule-executions](task-schedule-executions) | The `v1-functions` one-shot delayed execution scheduler, Rust | `appwrite/appwrite:<version>-task-schedule-executions` |
| [task-schedule-functions](task-schedule-functions) | The `v1-functions` cron & interval function scheduler, Rust | `appwrite/appwrite:<version>-task-schedule-functions` |
| [task-schedule-messages](task-schedule-messages) | The `v1-messaging` one-shot message scheduler, Rust | `appwrite/appwrite:<version>-task-schedule-messages` |
| [task-stats-resources](task-stats-resources) | The `v1-stats-resources` scheduler & realtime concurrency sampler, Rust | `appwrite/appwrite:<version>-task-stats-resources` |
| [worker-executions](worker-executions) | The `v1-executions` queue worker for NATS installations, Rust | `appwrite/appwrite:<version>-worker-executions` |
| [worker-functions](worker-functions) | The `v1-functions` queue worker (NATS + Redis), Rust | `appwrite/appwrite:<version>-worker-functions` |
| [worker-jobs](worker-jobs) | Applies orchestrator build callbacks on `v1-jobs`, opt-in Rust worker | `appwrite/appwrite:<version>-worker-jobs` |
| [worker-mails](worker-mails) | The `v1-mails` queue worker (template rendering + SMTP), Rust | `appwrite/appwrite:<version>-worker-mails` |
| [worker-builds](worker-builds) | The `v1-builds` queue worker (pure-Rust Git Smart HTTP template pushes + Entire HTTP packaging), Rust | `appwrite/appwrite:<version>-worker-builds` |
| [worker-maintenance](worker-maintenance) | The `v1-maintenance` queue worker (hands inactive projects' maintenance to the deletes queue), Rust | `appwrite/appwrite:<version>-worker-maintenance` |
| [worker-screenshots](worker-screenshots) | The `v1-screenshots` queue worker (browser preview capture + storage), Rust | `appwrite/appwrite:<version>-worker-screenshots` |
| [worker-videos](worker-videos) | The `v1-videos` queue worker (timelines, captions, HLS/DASH/CMAF renditions on ffmpeg, encrypted ones on Shaka Packager), Rust | `appwrite/appwrite:<version>-worker-videos` |
| [worker-webhooks](worker-webhooks) | The `v1-webhooks` queue worker (signed HTTP delivery + SSRF + alerts), Rust | `appwrite/appwrite:<version>-worker-webhooks` |

## Apps, packages, and app

| Directory   | Holds                                                   | Ships as                                 |
| ----------- | ------------------------------------------------------- | ---------------------------------------- |
| `app/`      | The PHP server: entrypoints, config, controllers, views | `appwrite/appwrite`                      |
| `packages/` | Utopia PHP libraries, autoloaded by the server          | Read-only mirrors at `utopia-php/<name>` |
| `apps/`     | Standalone applications                                 | Their own images                         |

`apps/console` is not `packages/console`: the latter is the `utopia-php/console` CLI library. Apps have no split mirror, no Composer autoload, and are excluded from the server's Docker build context.

## CI

The `changes` job, with the filters in [.github/filters.yml](../.github/filters.yml), decides which suites a run needs. A pull request that only touches `apps/console` skips the server build and E2E suite, and a server-only pull request skips the console checks and E2E.

| Workflow                                                              | Runs                                                                                      |
| --------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| [console.yml](../.github/workflows/console.yml)                       | Lint, unit tests, and build on every console change; E2E on same-repository pull requests |
| [console-staging.yml](../.github/workflows/console-staging.yml)       | Builds `appwrite/new:<sha>` and deploys it to staging on pushes to `main`                 |
| [console-production.yml](../.github/workflows/console-production.yml) | Builds `appwrite/new:<version>` and `<version>-self-hosted` and deploys to production     |

Pull requests that change `apps/console` also get a preview deployment from the `new-console` Appwrite Site, whose Git settings are recorded in [apps/console/appwrite.config.json](console/appwrite.config.json). A pull request from a fork builds only after a team member authorizes it from the bot comment.

## Releasing the console

Push an `apps/console/<version>` tag:

```bash
git tag apps/console/1.2.44
git push origin apps/console/1.2.44
```

Console releases are tags only. GitHub releases on this repository belong to the server, and `console/<version>` is the release tag of `packages/console`.
