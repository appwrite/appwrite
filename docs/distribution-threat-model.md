# Distribution threat model

Distribution builds customer code, holds signing keys and store credentials, and talks to the App Store and Google Play on the customer's behalf. This document is the written threat model that gates general availability. It covers the server in this repository. The macOS host agent and the build and tools images live in the runner repository; this document names what the server expects of them.

Each section states what is enforced and where, then what is not. Paths are relative to the repository root. `DOM` is [`src/Appwrite/Distribution`](../src/Appwrite/Distribution) and `HTTP` is [`src/Appwrite/Platform/Modules/Distribution/Http/Distribution`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution).

## Assets

| Asset | Where it lives | Who may read it |
|-------|----------------|-----------------|
| Store credentials (App Store Connect key, Google service account) | `distributionConnections.credentials`, encrypted | The server workers only. Never placed in a job, a lease, a log or a response |
| Android upload keystore and passwords | `distributionSigningIdentities.secret`, encrypted | The trusted sign job, for one artifact, as a one-time download |
| iOS certificate, password and profiles | `distributionSigningIdentities.secret`, encrypted | The runner that holds the build's lease, inside the lease assignment |
| Secret variables (the app's and the project's) | `variables`, encrypted | Build environments. API responses hide the value |
| Provider tokens (GitHub, GitLab, Gitea, Bitbucket) | `installations` | The server, and the source descriptor for the token's lifetime (see [residual risks](#residual-risks)) |
| Callback keys, runner and lease tokens, enrolment secret | Environment, or derived from it | See [keys and tokens](#keys-and-tokens) |
| Artifacts, signed bundles, logs | Distribution device, `app-{projectId}` root | The project, through `distribution.read` |

## Trust zones

| Zone | Runs customer code | Holds |
|------|--------------------|-------|
| Build plane job (Linux) | yes | source, variables. No API key, signing material or store credential ([`Builds::payload()`](../src/Appwrite/Distribution/Builds.php)) |
| Signing plane job (Linux, tools image) | no | the Android keystore for one artifact; inspects untrusted bundles without extracting them |
| macOS host agent | no | its runner token, lease tokens, the signing identity in transit, the source descriptor |
| macOS build VM | yes | source, variables, and the target's iOS signing identity in a temporary keychain |
| Orchestrator | no | the job specifications it runs, including each job's callback key and source download; on self-hosted, the Docker socket and the S3 keys |
| API and workers | no | everything, decrypted only in memory |

## Keys and tokens

### Callback keys

The orchestrator signs every job callback to `POST /v1/distribution/events` with HMAC-SHA256 over the raw body. [`Builds::secret()`](../src/Appwrite/Distribution/Builds.php) picks the key by plane:

- the build plane uses `_APP_DISTRIBUTION_CALLBACK_SECRET`, the signing plane (`inspect`, `sign`) uses `_APP_DISTRIBUTION_SIGNING_CALLBACK_SECRET`;
- when one is empty, its key is derived as `hash_hmac('sha256', 'distribution:{plane}', _APP_JOBS_SECRET)` with `{plane}` set to `build` or `signing`, so the two derived keys never match;
- an empty or placeholder `_APP_JOBS_SECRET` is returned unchanged, and [`JobsSecret::verify()`](../src/Appwrite/Auth/JobsSecret.php) refuses it, so verification fails closed.

[`HTTP/Events/Create.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Events/Create.php) verifies the body against both keys, then requires the key that matches the event's `meta.stage`: a build-signed `inspect` or `sign` event is refused as a forgery. It then drops, without queuing, any event more than 900 seconds from now (`Builds::stale()`), whose `meta.projectId` is not the `project` it was posted for, or whose `jobId` does not start with `dist-`. The builds worker ([`Workers/Builds.php`](../src/Appwrite/Platform/Modules/Distribution/Workers/Builds.php)) applies an event only to the subject's current job and attempt, and de-duplicates build-stage events.

Not enforced:

- **A shared orchestrator can derive the signing key.** The derivation input is `_APP_JOBS_SECRET`, which the self-hosted orchestrator holds as its `API_KEY` ([`docker-compose.yml`](../docker-compose.yml)). Any orchestrator, or anything else, that knows `_APP_JOBS_SECRET` can compute both plane keys and forge signing results. Setting `_APP_DISTRIBUTION_JOBS_SECRET` or `_APP_DISTRIBUTION_SIGNING_JOBS_SECRET` does not change this: they authenticate Appwrite to the orchestrators, not the callbacks. Separation needs both `_APP_DISTRIBUTION_CALLBACK_SECRET` and `_APP_DISTRIBUTION_SIGNING_CALLBACK_SECRET` set to distinct values, and `_APP_DISTRIBUTION_SIGNING_JOBS_HOST` pointing at an orchestrator the build plane cannot reach. On the default self-hosted stack one orchestrator runs both planes and receives both keys in its job specifications anyway, so the keys separate the planes against a build job, not against the orchestrator.
- Two explicit callback secrets set to the same value are not rejected; that collapses the planes.
- A captured signed callback replays for up to 900 seconds. The worker's binding to the current job and attempt limits what a replay can change.

### Runner tokens

A runner authenticates with `{runnerId}.{nonce}.{mac}`, where `mac` is HMAC-SHA256 of `runner:{runnerId}.{nonce}` under `hash_hmac('sha256', 'distribution:runner', _APP_OPENSSL_KEY_V1)` ([`DOM/Runner/Token.php`](../src/Appwrite/Distribution/Runner/Token.php), [`Runners::secret()`](../src/Appwrite/Distribution/Runners.php)). Routes verify the MAC and that the token names the `:runnerId` in the path before any read, then [`Runners::held()`](../src/Appwrite/Distribution/Runners.php) loads the runner and compares the SHA-256 of the token with the one stored at enrolment. Only the hash is stored. A runner that is gone is refused with 401, which stops its agent.

Consequences of keying on `_APP_OPENSSL_KEY_V1`:

- **Rotating `_APP_OPENSSL_KEY_V1` revokes every runner and every lease token at once.** Every agent must enrol again. There is no separate runner key, and `_APP_OPENSSL_KEY_V2` is not consulted. The same key encrypts the platform's data, so rotation is not a practical way to revoke runners; use the delete route below.
- **All regions must share `_APP_OPENSSL_KEY_V1`.** Runner and lease rows live in the platform database. A runner claims through the endpoint it enrolled with, then calls the lease's own endpoint, which is the API of the project's region. A region with a different key refuses every token the others issued.
- Without the key, enrolment and claims answer 500 (`Token::KEY_REQUIRED`) and nothing is stored.

### Lease tokens

A claim issues `{leaseId}.{runnerId}.{projectInternalId}.{nonce}.{mac}` under `hash_hmac('sha256', 'distribution:lease', _APP_OPENSSL_KEY_V1)` ([`DOM/Lease/Token.php`](../src/Appwrite/Distribution/Lease/Token.php)) and stores its SHA-256 on the lease. Every route under `/v1/distribution/runners/:runnerId/leases/:leaseId` checks, in order: the MAC; that the token names the path's runner and lease; that it names the internal id of the `project` the request was routed to; then [`Leases::held()`](../src/Appwrite/Distribution/Leases.php), which requires the lease row to name the same runner and project and to hold this token's hash. A lease lives 300 seconds (`Leases::TTL`) and is extended only while it is its build's current, active attempt (`Leases::renew()`).

### Enrolment secret and revocation

`_APP_DISTRIBUTION_RUNNER_SECRET` is compared with `hash_equals()` by `POST /v1/distribution/runners` ([`HTTP/Runners/Create.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Runners/Create.php)) and `DELETE /v1/distribution/runners/:runnerId` ([`HTTP/Runners/Delete.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Runners/Delete.php)). Empty keeps both closed. Both routes allow 10 failures per IP.

**`DELETE /v1/distribution/runners/:runnerId` revokes one runner.** [`Runners::revoke()`](../src/Appwrite/Distribution/Runners.php) releases every lease the runner holds, deletes the row (which invalidates its token), and releases again to catch a claim that raced the first pass. The route then queues a reconcile for each released build so another runner picks it up. **The enrolment secret must also be rotated**: whoever holds it can enrol a new runner the next second. The secret is fleet-wide: its holder can enrol any number of runners (successful enrolments are not rate limited) and revoke any runner.

### Signing tokens

On a local device the sign job fetches its keystore from `GET /v1/distribution/apps/:appId/builds/:buildId/signing` with a one-time token ([`DOM/Signing.php`](../src/Appwrite/Distribution/Signing.php)): 32 random bytes, only the hash cached, bound to the project, app, subject and attempt, valid for 600 seconds and spent by the first redeem. [`HTTP/Apps/Builds/Signing/Get.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Apps/Builds/Signing/Get.php) serves only the identity recorded on the artifact's current sign job. On a remote device the bundle is written to an object key with 32 random bytes in its name and deleted when the attempt is revoked.

## Lease isolation

Enforced:

- **One holder.** [`Leases::claim()`](../src/Appwrite/Distribution/Leases.php) leases a row by compare-and-set on its `$updatedAt`, so two runners never hold the same lease, and refuses a runner at its `capacity`.
- **A lease names one build.** The build names its lease (`jobId`) before the lease row exists ([`Builds::lease()`](../src/Appwrite/Distribution/Builds.php)), and [`Builds::claim()`](../src/Appwrite/Distribution/Builds.php) assigns only when the build is active, in the build stage, and on the lease's id and attempt. Anything else releases the lease.
- **Project binding.** The claim route checks that the lease's project still has the internal id the lease recorded, so a project deleted and recreated under the same id gets nothing. The token carries that internal id and every lease route compares it with the routed project.
- **Reads past permissions are narrow.** [`HTTP/Runners/Leases/Source/Get.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Runners/Leases/Source/Get.php) reads only the build the held lease names, its app and that app's installation, and only while the lease is live and current.
- **Events and artifacts are rewritten to the lease.** [`Leases::event()`](../src/Appwrite/Distribution/Leases.php) requires event ids of the form `{leaseId}-{digits}` and replaces `jobId` and `meta` with the lease's own, so a runner cannot report for another build. The uploaded artifact's id is derived from the lease id (`Leases::artifact()`).
- **Revocation ends leases.** [`Runners::revoke()`](../src/Appwrite/Distribution/Runners.php) releases the runner's leases before and after deleting its row. [`Leases::claim()`](../src/Appwrite/Distribution/Leases.php) reads the runner again after its compare-and-set and releases the lease when the runner is gone, so a claim that raced the revoke hands out no token. [`Leases::renew()`](../src/Appwrite/Distribution/Leases.php) releases the lease of a revoked runner instead of extending it, and the extend answers `canceled: true`. The events, artifact, source and status routes act only on a lease whose status is `leased`, so a released lease reports, uploads, reads and requeues nothing.
- **Secrets.** The assignment ([`Builds::assignment()`](../src/Appwrite/Distribution/Builds.php)) carries the target's iOS signing identity, with profiles only for valid bundle identifiers. No store credential or API key is in it.

Not enforced:

- Runners are one shared pool for every project on the host. Labels select an Xcode version, not a tenant, and claims are not filtered by region. Any runner may receive any project's iOS build, with its source, variables and signing identity.
- [`Leases::held()`](../src/Appwrite/Distribution/Leases.php) does not read the runner; the lease routes rely on the release above. A request already past its status check when the revoke releases the lease still completes: an events batch is queued and an upload is stored. The agent learns of the revoke at its next extend, at most 300 seconds later, or its next claim, which answers 401.

## Webhook signature gating

**App Store Connect.** [`DOM/Webhooks.php`](../src/Appwrite/Distribution/Webhooks.php) registers one webhook per iOS target with a fresh 32-byte secret, kept in the connection's encrypted credentials because Apple never returns it. [`HTTP/Webhooks/Apple/Create.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Webhooks/Apple/Create.php):

- refuses the console project and a disabled service;
- loads only the connection named in the path and verifies the body's HMAC against that target's secret before any other read; an empty secret never verifies;
- reads the target and its submissions only after verification, and only when the target still uses that connection;
- de-duplicates by event id for 24 hours in the cache;
- trusts nothing in the body but its `id` and `type`: it only queues a reconcile, which reads state from the store.

A webhook carries no timestamp, so a captured delivery replays after 24 hours; the result is one extra reconcile. Deleting a target removes its secret ([`Targets/Delete.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Apps/Targets/Delete.php)), so a webhook left at Apple stops verifying.

**Git providers.** Push triggers reuse the VCS module's signature check (`validateWebhookEvent()` in [`VCS/Http/GitHub/Events/Create.php`](../src/Appwrite/Platform/Modules/VCS/Http/GitHub/Events/Create.php) and its Gitea, GitLab and Bitbucket siblings). A build is keyed on its commit, and a tag build on the commit the provider resolves the tag to, so a forged delivery cannot choose what is built.

## Adversaries

### Malicious build script

Customer code runs in the build plane job (Android) or the build VM (iOS).

- **Contained:** no API key, store credential or Android keystore enters a build job. The job's output reaches storage only under its own project's `app-{projectId}` root. The Android keystore is applied by a separate sign job that refuses a bundle whose package is not the target's identifier (tools image, runner repository). Logs mask every secret variable value and signing password of 8 characters or more ([`DOM/Logs.php`](../src/Appwrite/Distribution/Logs.php)).
- **Exposed:** the job sees every app and project variable, secret or not, and has public internet, so it can exfiltrate them. On iOS the VM holds the target's signing identity in a temporary keychain while customer code runs, so the script can use it and should be assumed able to export it. On self-hosted Docker the job shares the `appwrite` network with the database and Redis (see [T1](#residual-risks)). The build cache is keyed by project, target and image, not by reference ([`Builds::cache()`](../src/Appwrite/Distribution/Builds.php)), so a build of one branch can poison the next build of another.

### Malicious dependency

A dependency runs with exactly the build script's reach, above. Platform images pin versions and lock fastlane and gems (runner repository), so a platform dependency changes only with an image release. Nothing inspects customer dependencies.

### Compromised runner host

- **Gets:** every iOS build it claims, of any project, with source, variables and signing identity, while its token is valid. The enrolment secret too, if the operator left the secret file on the host after enrolment, and with it the whole fleet. The source descriptor of a non-GitHub repository carries a provider token that outlives the build.
- **Bounded by:** a per-runner token, stored as a hash; lease tokens bound to one build; 300-second leases renewed only while current; no store credential, no Android keystore and no `_APP_MANAGER_KEY` in any lease.
- **Response:** `DELETE /v1/distribution/runners/:runnerId`, then rotate `_APP_DISTRIBUTION_RUNNER_SECRET` on the server and every other host, then rotate the signing identities and provider installations the host could have read.

### Compromised orchestrator node

- **Gets:** every job specification it runs: source downloads with their provider tokens, variables, each job's callback key, and on the signing plane the keystore download. On self-hosted it also holds the Docker socket, which is root on the host and reaches every container, and the S3 keys of the whole storage bucket. It knows `_APP_JOBS_SECRET`, so unless both callback secrets are set explicitly it derives both callback keys and can forge any job result, signing results included, for any project.
- **Bounded by:** nothing on the self-hosted stack. On Cloud, by running the signing plane as a separate orchestrator with its own `_APP_DISTRIBUTION_SIGNING_JOBS_SECRET` and an explicit `_APP_DISTRIBUTION_SIGNING_CALLBACK_SECRET`: a compromised build-plane orchestrator then cannot forge signing results or read keystores.

### Stolen API key

The six scopes are defined in [`app/config/scopes/project.php`](../app/config/scopes/project.php). Every write except `createCheck` carries an audit label.

| Scope | Grants | Worst case |
|-------|--------|------------|
| `distribution.read` | read apps, targets, variables (secret values hidden), builds, logs, artifacts, releases, listings; run checks | downloads every built artifact; spends the project's store quota through `createCheck`, which allows 60 a minute per project with every caller counted ([`Checks/Create.php`](../src/Appwrite/Platform/Modules/Distribution/Http/Distribution/Apps/Checks/Create.php)) |
| `distribution.write` | create, update and delete apps, targets, variables, artifacts, releases, listings; start and cancel builds | runs any command as the build, because install and build commands are target fields: reads every secret variable and, on iOS, the signing identity of any iOS identity it attaches to a target. Cannot approve a target, that is turn on `automatic` with `track` `production`, and cannot change what an approved target ships: its settings, its app's source (framework, repository, branches, paths, tags, root directory) and variables, turning its app's push builds on (`enabled` or `providerDeployments`), or a manual build of it. Each also needs `distribution.submissions.write` ([`Approval`](../src/Appwrite/Distribution/Approval.php)). Turning `automatic`, `enabled` or `providerDeployments` off needs only `distribution.write` |
| `distribution.credentials.read` | list and get connections and signing identities | metadata only; secrets are never returned |
| `distribution.credentials.write` | create, update, delete and download connections and signing identities | downloads every signing identity (audited as `distribution.signingIdentity.download`); replaces store credentials |
| `distribution.submissions.read` | list and get submissions | release state only |
| `distribution.submissions.write` | create submissions; change, halt, resume and cancel rollouts | ships any ready artifact of the project to any track, production included |

## Residual risks

1. **T1: self-hosted builds share the Docker network.** The orchestrator attaches every job container to `ORCHESTRATOR_NETWORK` (`appwrite`), which also carries the database, Redis and the API, and cannot filter egress. A build that reaches Redis can write queue messages straight to the workers, which bypasses every callback signature above. Function and site builds have the same exposure. A dedicated jobs network is the planned fix.
2. **The non-GitHub source descriptor carries the provider token.** For GitLab and Gitea the archive URL has the installation's token in its query; for Bitbucket it is the `Authorization` header ([`packages/vcs/src/Adapter/Git`](../packages/vcs/src/Adapter/Git)). It reaches the orchestrator (Android) or the host agent (iOS) and works for every repository that installation can read, for the token's lifetime. GitHub's URL is a short-lived link to one archive. Proxying the archive through the API removes the exception.
3. **Repository access ships to production.** Every successful build of an approved target is submitted to production, so whoever can push to a branch or tag the app builds releases the app. The branch and tag rules need `distribution.submissions.write` to change, but the repository's own permissions decide who pushes.
4. **The iOS signing identity sits next to customer code** in the build VM. `inject` is the only value of `_APP_DISTRIBUTION_IOS_SIGNING` today.
5. **A revoke does not interrupt requests in flight.** A lease request that passed its status check before the revoke released the lease completes, and the agent stops at its next extend (see [lease isolation](#lease-isolation)).
6. **The Google edit claim can stall for 65 minutes.** The Redis claim on a service account and package is held for `Submissions::HOLD` (3900 seconds) across every project on the host ([`Submissions::claimLock()`](../src/Appwrite/Distribution/Submissions.php)). A submission whose worker dies adopts its own claim again on its next tick, so a crash alone stalls nobody. Deleting a submission with its project, app or release frees its claim ([`Submissions::unclaim()`](../src/Appwrite/Distribution/Submissions.php), called by the deletes worker); that free is best effort, so a lock pool outage during the delete leaves the claim to lapse. Other submissions of that account and package wait until the claim lapses only when the submission holding it never runs again and does not release it, for example when its schedule is lost or a release fails.
7. **Key coupling.** Runner and lease tokens share `_APP_OPENSSL_KEY_V1` with data encryption, every region must share it, and rotating it revokes the whole fleet.
8. **Plain HTTP.** With `_APP_OPTIONS_FORCE_HTTPS=disabled`, `Builds::api()` gives runners an `http` endpoint, so runner and lease tokens, and the assignment's signing identity, cross the network unencrypted.
9. **The Docker socket is every signing secret.** On self-hosted the trusted sign job shares a daemon with untrusted builds; whoever reaches the socket reaches every keystore that passes through a sign job.

## Operator checklist

- Set `_APP_OPENSSL_KEY_V1`, `_APP_JOBS_SECRET` and `_APP_DISTRIBUTION_RUNNER_SECRET` to generated values. Keep `_APP_OPENSSL_KEY_V1` identical in every region.
- Set `_APP_DISTRIBUTION_CALLBACK_SECRET` and `_APP_DISTRIBUTION_SIGNING_CALLBACK_SECRET` to two different values whenever an orchestrator other than the signing one knows `_APP_JOBS_SECRET`.
- Run signing on its own orchestrator (`_APP_DISTRIBUTION_SIGNING_JOBS_HOST`, `_APP_DISTRIBUTION_SIGNING_JOBS_SECRET`) wherever untrusted builds and signing must not share a host.
- Serve the API over HTTPS for runners.
- Delete the enrolment secret file from a runner host once it has enrolled.
- To revoke a runner, delete it and rotate the enrolment secret.
- Grant `distribution.write` only where store access is acceptable.
