# Releases

Self-hosted ships on two channels. Cloud is separate: it builds from `cl-*` tags to `appwrite/ce` via [`publish.yml`](../.github/workflows/publish.yml) and nothing below applies to it.

| Channel | Source | Trigger | Tags on `appwrite/appwrite` |
|---------|--------|---------|------------------------------|
| stable | release branch `X.Y.x`, cut from `main` for every minor | GitHub Release, published after admin approval | `X.Y.Z` (immutable), `X.Y`, `X`, `latest` |
| nightly | newest CI-green commit on that branch | daily at 00:00 UTC, or `workflow_dispatch` | `X.Y-nightly.<date>` (one a day), `X.Y-nightly`, `nightly` |

[`nightly.yml`](../.github/workflows/nightly.yml) builds the channel; [`security-scan.yml`](../.github/workflows/security-scan.yml) is the Trivy scan that used to own that file name. `X.Y` comes from the branch name and `<date>` is `YYYYMMDD`, so `2.0.x` publishes `2.0-nightly.20260915`. The tag is a label, not a version the product reads: `migrate` keys off `APP_VERSION_STABLE` compiled into the image, and the `VERSION` build arg only sets `_APP_VERSION`. The branch is rebuilt daily whether or not it moved, so the channel carries base image security fixes. Only the newest release branch is built, so an `X.Y-nightly` tag stops moving once a newer line opens. A minor tagged from `main` without its own `X.Y.x` branch leaves nightly on the previous line, which is what happened with 2.2.0 (no `2.2.x`, so nightly stayed on `2.1-nightly`). Always cut the branch.

Four rules keep the channel safe:

1. **A patch never adds a migration.** Map a new patch to the previous version's class in `Migration::$versions`. A fix that needs a schema change is a minor. This is what lets a nightly user roll back to yesterday's build, and `1.9.6` (which introduced V25) is the exception not to repeat.
2. **Nightly publishes only a CI-green commit** rather than the tip, so a red branch delays the channel instead of breaking it.
3. **The release branch stays releasable.** Backports land as complete cherry-picks, behind a flag when the fix is not finished.
4. **Nightly publishes to `appwrite/appwrite` only.** It must never be able to push to `appwrite/ce`.

Self-hosters opt in through `_APP_VERSION`, which every service in `docker-compose.yml` already resolves (`${_APP_IMAGE:-appwrite/appwrite}:${_APP_VERSION:-latest}`), or with `--channel` on [`install`](../src/Appwrite/Platform/Tasks/Install.php) and [`upgrade`](../src/Appwrite/Platform/Tasks/Upgrade.php):

```
_APP_VERSION=2.0-nightly     # then: docker compose pull && docker compose up -d && docker compose exec appwrite migrate
```

Nightly is unsupported, has no SLA, and only ever moves within one patch line. `X.Y-nightly` is the form to recommend; the bare `nightly` tag follows the newest line and will jump minors and majors.

## Patch train

Patches leave on a schedule so that "is this worth a release?" stops being a per-fix decision:

- **Weekly**, on the active release branch, if at least one user-visible fix landed since the last tag. If nothing landed, skip the release without announcing it.
- **Security and data-loss fixes ship out of band**, same day.
- **Backports are labelled, not remembered.** Fixes land on `main`; a `backport X.Y.x` label opens the cherry-pick PR.
- **A console publish is a release trigger.** The console is pinned (`appwrite/new:X.Y.Z`) in `docker-compose.yml`, so a console-only fix reaches self-hosters only through an `appwrite/appwrite` patch. Bump the pin, let CI pass, and let it ride the next train.

## Release branch

Every release is tagged from its `X.Y.x` branch, never from `main`. The branch gives a stable target to test before tagging, and it is what nightly and backports follow.

1. **Minor:** cut `X.Y.x` from `main`. **Patch:** reuse the existing `X.Y.x`. `bin/release prepare` does this.
2. Open the prep PR against `X.Y.x`, with the [version bump](#version-bump) and the [environment variable sync](#environment-variables). For a minor, the [migration sync](#migration-library) lands on `main` first, so `prepare` picks it up.
3. Open a PR from `X.Y.x` into `main`. For a minor, `X.Y.x` starts at `main`, so this PR can only open once the prep PR has merged into `X.Y.x`. Run both [gates](#self-hosted-rc--final) locally against `X.Y.x` and record the results, with the exact commit SHA tested, in this PR, so it is the release's test record. Tag that SHA, then merge this PR after the release is published so the version bump and any release-only fixes land back on `main`.

If a fix must reach the release while the prep PR is open, land it on `main` and move `X.Y.x` up to `main` (a plain push while `X.Y.x` has no commits of its own, a backport after that). Then merge `X.Y.x` into `release/X.Y.Z`. Do not rebase the prep branch: `release/*` can't be force-pushed.

## Version bump

[`bin/release`](../bin/release) runs on the host and does the mechanical part:

```
bin/release prepare X.Y.Z   # branch release/X.Y.Z off origin/X.Y.x (origin/main for a minor), bump, commit, draft notes
bin/release push X.Y.Z      # push release/X.Y.Z as reviewed (and X.Y.x for a minor), open the prep PR and the X.Y.x → main PR
bin/release check X.Y.Z [--ref=<commit>]
```

`prepare` refuses a dirty tree, an existing tag or an existing `release/X.Y.Z`, never touches a local `X.Y.x`, and fails if the result does not pass `check`. Review and amend its commit and draft before `push`, which pushes them as they are and regenerates nothing. It changes:

- [`app/init/constants.php`](../app/init/constants.php): `APP_VERSION_STABLE`.
- [`README.md`](../README.md) and [`README-CN.md`](../README-CN.md): every `appwrite/appwrite:X.Y.Z` install snippet.
- [`docker-compose.yml`](../docker-compose.yml): the `appwrite-console` image, set to the newest of the last 10 `apps/console/<version>` tags on this repository whose `appwrite/new:<version>-self-hosted` image is on Docker Hub (`console-production.yml` publishes it a few minutes after the tag). The console releases often, so a pin already bumped on `main` is usually stale.
- [`src/Appwrite/Migration/Migration.php`](../src/Appwrite/Migration/Migration.php): maps the version to the previous version's class unless it is already mapped. It warns when migrations changed since the last tag; then confirm the class stays idempotent for installs that already ran it. A minor that needs a new class gets it by hand. `check` fails a patch that maps to a different class than the previous version (rule 1).

A **minor** (`2.2.0` → `2.3.0`) is anything with new public API, a schema change or removed env vars. A **patch** is fixes only (see rule 1). A **major** (`2.7.0` → `3.0.0`) is a minor that breaks a public contract a self-hoster or an SDK caller relies on without a request or response filter covering it: a changed response shape, a removed or reordered parameter, a service the compose file now requires. The tooling treats it as a minor (`3.0.x` is cut from `main`), but the notes open with a `### Breaking changes` section, and every filter threshold added since the previous release names the major (`version_compare($format, '3.0.0', '<')`), not the minor `main` was heading for.

After a major ships, the previous line keeps getting security and data-loss patches only, from its own `X.Y.x` branch. `bin/release publish` creates those releases with `--latest=false`, and the old line's `release.yml` needs `flavor: latest=false` before its first patch after the major, or the patch moves the `latest` image tag back to it (1.9.7 added this for `1.*`). Its `X` tag (`2`) stays on the old line.

`prepare` also writes a release-notes draft to the git directory (its path is printed, and `push` uses it as the prep PR body): the section skeleton of the published [2.2.0 release](https://github.com/appwrite/appwrite/releases/tag/2.2.0) with the install and upgrade commands and contributors filled in, followed by GitHub's generated PR list. Rewrite it in the prep PR body so it is reviewed with the bump, listing only what a self-hosted user can reach through the API and the pinned console. Leave out API additions that have no console screen yet, and say so in the PR. The generated list compares the previous tag, which sits on its patch branch, with `main`, so fixes already backported into an earlier patch show up again; drop them (about a third of the 2.7.0 list). Check console items against the pinned console tag, not `main`. Check every item against the `self-hosted` profile in [`apps/console/src/lib/console-profiles.ts`](../apps/console/src/lib/console-profiles.ts): console features that are off there (the activity log, the email verification page, account MFA, OAuth sign-in, …) are Cloud-only. Infrastructure self-hosters can't turn on, such as NATS queues, stays out too. The sections:

- one intro paragraph: themes, console version, upgrade effort
- `### Highlights`, including the console bump
- `### Fixes`, grouped by area in bold (`**Auth**`, `**Databases**`, …), each with PR numbers and `Fixes #N`
- `### Under the hood`
- `### Removed`: env vars, collections and features that are gone
- `### Install` and `### Upgrade`: the commands, what `migrate` changes, and any manual steps
- `### Contributors`

`APP_CACHE_BUSTER` is not a version number and does not track releases. It salts the response cache key in [`Request::cacheIdentifier()`](../src/Appwrite/Utopia/Request.php) for the routes labelled `cache` (file preview, avatars). Bump it only when cached output would now be wrong — a changed image pipeline or new bundled avatar assets — since every bump orphans every entry and regenerates them.

## Environment variables

Every `_APP_` variable a user can set needs a definition in [`app/config/variables.php`](../app/config/variables.php). The installer builds `.env` from it and the [environment variables docs page](https://appwrite.io/docs/advanced/self-hosting/configuration/environment-variables) follows it, so a variable without a definition exists only in `docker-compose.yml` and in whatever the release notes say. Before pushing the prep PR, sync the two for everything that changed since the previous release:

- A variable added to `docker-compose.yml` gets a definition in the right category, with `introduction` set to `X.Y.Z` and a real default. If users should not set it, add it to `INTERNAL` in `bin/release` with the reason instead.
- A variable that no code reads is removed from `docker-compose.yml`, `.env` and `variables.php`, not documented.
- A definition added since the previous release has `introduction` set to `X.Y.Z`, not a placeholder such as `TBD`.
- Every variable the release notes tell users to set, rename or remove matches `variables.php`.

`bin/release prepare` warns about the first three, and `push`, `check` and `publish` fail on them. The fourth needs a read of the notes. The console's environment variables page gets the same rows (see [Website and docs](#website-and-docs)).

## Migration library

Projects move between installs and to Cloud through the migration package in [`packages/migration`](../packages/migration). It reads the source with sdk-for-php (`appwrite/appwrite`) and writes the destination through the same SDK or straight to the platform database, so a field that a release adds is dropped on migration until the package carries it, and it can only carry it once sdk-for-php has the method. sdk-for-php is generated from this repository's code, so release it from the release code rather than waiting for one that follows the release.

For a minor, before the prep PR:

1. Run `bin/release prepare X.Y.Z` and keep `release/X.Y.Z` local.
2. Generate sdk-for-php from that branch with the `release-sdk` skill in `appwrite-labs/cloud` (`server php --version=X.Y.x`), stopping before its push. Before its `specs` step, copy the branch's `src`, `app` and `packages` over `vendor/appwrite/server-ce`, so the spec reads `X.Y.Z` and the SDK sends `X-Appwrite-Response-Format: X.Y.Z`.
3. Copy the generated SDK's `src` over `vendor/appwrite/appwrite/src` here and run the package's unit suite: `vendor/bin/phpunit -c packages/migration/phpunit.xml --bootstrap vendor/autoload.php --testsuite unit`. `AppwriteSdkCoverageTest` fails for every SDK parameter or project method that the Appwrite destination neither sends nor records as skipped. Carry each one through the resource, the Appwrite source and the Appwrite destination, or add it to the test's skip list with the reason. A new resource type adds a value to the `AppwriteMigrationResource` enum, so regenerate the SDK afterwards, from the branch with the change.
4. Release the SDK (the rest of the skill), then open a PR on `main` with the migration change and `appwrite/appwrite` bumped in `composer.json` and `packages/migration/composer.json`. Cover each new field with an assertion in [`tests/e2e/Services/Migrations`](../tests/e2e/Services/Migrations).
5. Once it merges, delete the local `release/X.Y.Z` and run `prepare` again.

The source reads servers older than the release, so a response model field the release adds must hydrate when it is missing. The generated model fills a missing field from the spec's `default`, but an object default (`new \stdClass()`) never reaches the spec, so give a new nested-model rule `'required' => false` (2.7.0 did this for the project's `prefs`).

A patch needs this only when a fix changes a field that migration carries.

## Publish

The agent running the release does the steps below with the `gh` CLI (and `aws` for oss.appwrite.org), but asks the admin running the release (a maintainer) for explicit approval before each outward-facing one: merging a PR, publishing the GitHub Release, merging the cloud specs PR, dispatching the specs workflow, merging `appwrite/specs` PRs, pushing an `apps/console/<version>` tag, and touching oss.appwrite.org. One approval covers one step, not the rest of the list.

1. Merge the prep PR into `X.Y.x` once CI is green, then pass both [gates](#self-hosted-rc--final) locally and record them, with the tested SHA (`git rev-parse origin/X.Y.x`), in the `X.Y.x` → `main` PR. Anything merged into `X.Y.x` after that needs the gates again and a new SHA.
2. Publish the GitHub Release on the tested commit, not the branch, with the reviewed notes as the body: `bin/release publish X.Y.Z --sha=<tested-sha> --notes=notes.md`. It fails unless the commit is on `origin/X.Y.x` and passes `check`, the tag is absent or already on that commit, and the image is not on Docker Hub yet. It warns when `X.Y.x` has moved past the tested commit, then asks you to type the version before running `gh release create`. [`release.yml`](../.github/workflows/release.yml) builds amd64+arm64 and pushes `X.Y.Z`, `X.Y`, `X` and `latest` (metadata-action adds `latest` for semver tags). It refuses a version already on Docker Hub, because published tags are immutable. Never re-tag: ship the next patch instead.
3. Watch the `Release` workflow run through to a pushed image.
4. Merge the `X.Y.x` → `main` PR with `gh pr merge --merge` and no `--delete-branch`, so `X.Y.x` stays. Nightly and backports build from it; when 2.3.x was deleted, nightly fell back to 2.0.x and failed daily until 2.4.x existed. The PR needs an approving review; the hansi or tenki review bots count, and a `@hansi-codes review` comment starts one.
5. Open and merge the cloud specs PR ([Cloud PR](#cloud-pr)), then generate and merge the specs ([Generate](#generate)).
6. Merge the console PR ([Website and docs](#website-and-docs)) with the changelog entry and the new API reference version, then release the console with the next `apps/console/<version>` tag.
7. Upgrade [oss.appwrite.org](https://oss.appwrite.org/) to `X.Y.Z`. It runs on EC2 in the Appwrite AWS account (`eu-central-1`, instance named `oss-production`). Log in with `aws sso login --profile <admin-profile>`, then open a shell over SSM (`aws ssm start-session --target <instance-id>`) and upgrade the self-hosted install as usual. Snapshot its EBS volume first (`aws ec2 create-snapshot --volume-id <root-volume-id>`, the volume from `aws ec2 describe-instances --instance-ids <instance-id>`); the snapshot captures the volume when the call returns, so the upgrade can start while it is still `pending`, but it can only be restored once it reaches `completed` (`aws ec2 wait snapshot-completed --snapshot-ids <id>`). It is crash-consistent, like pulling the power: MariaDB or PostgreSQL recover on start. Afterwards check that `https://oss.appwrite.org/v1/health/version` reports `X.Y.Z` with a valid certificate (`echo | openssl s_client -connect oss.appwrite.org:443 -servername oss.appwrite.org | openssl x509 -noout -enddate`). The apex certificate is Appwrite's own, not Traefik's wildcard; renew it with `docker compose exec appwrite ssl --domain=oss.appwrite.org` (appwrite-labs/infrastructure#1014).
8. Update the deployment templates: the [Helm chart](https://github.com/appwrite/helm-chart) (follow its `RELEASING.md`), [Dokploy](https://github.com/Dokploy/templates) and [Coolify](https://github.com/coollabsio/coolify). Prepare them while the gates run, but open every PR as a draft (`gh pr create --draft`) and mark it ready only after the GitHub Release is published and its images are on Docker Hub, with the template pinning the same console tag as the release. A ready PR for a version that doesn't exist yet asks third-party maintainers to review images they can't pull. Coolify only takes PRs from collaborators and needs a linked discussion first, so once the template works on a local Coolify deploy, post it under the repository's Improvement Requests discussions with a link to the branch instead of opening a PR.

## Specs

Versioned API specs and SDK examples live in [`appwrite/specs`](https://github.com/appwrite/specs) (`specs/X.Y.x/open-api3-X.Y.x.json`, `examples/X.Y.x/`). They are published by the **Generate Specs** workflow (`.github/workflows/specs.yml`) in `appwrite-labs/cloud`, which pulls this repo in as `appwrite/server-ce` (`dev-main`). The `latest` run goes from cloud `main`. The `X.Y.x` run goes from cloud `main` for `X.Y.0` and from the cloud branch `specs-X.Y.x` for every patch after it ([Release line branch](#release-line-branch)), never from a one-off branch. `X.Y.x` must describe exactly the released code, so that run pins `server-ce` to the release tag inside the job instead of using the locked `dev-main`, which may lack release-only fixes and carry unreleased work from `main`. `latest` describes `main` and keeps the locked `dev-main`.

### Cloud PR

The workflow cannot generate `X.Y.x` until cloud `main` knows about it, so every release starts with a cloud PR, `chore(specs): prepare X.Y.x`, opened after the `X.Y.x` → `main` merge and merged before any workflow run. It must contain:

- [ ] `appwrite/server-ce` locked at the release commit (`git rev-parse X.Y.Z`), so the locked `dev-main` includes the release for the `latest` run. Set the constraint to `dev-main#<sha>`, run `composer update appwrite/server-ce appwrite/appwrite`, restore `dev-main` and run `composer update --lock`, so only `composer.lock` changes. The release's sdk-for-php comes with it.
- [ ] `X.Y.x` added to the `version` choices in `specs.yml`, directly under `latest`.

Do not take the tip of `main`: it carries whatever merged after the release, and in 2.7.0 that was an agents redesign (appwrite/appwrite#15223, 166 PHPStan errors in Cloud) and a streaming change Cloud's Sites lane fails (appwrite/appwrite#13314). Those belong in their own Cloud bump. A review bot may flag fixes from `main` that the lock leaves out; they are not regressions when the previous lock lacked them too.

Merge it once cloud CI is green. The lock also moves what Cloud builds from, so treat it like any other cloud dependency bump. Cloud classes that call a server-ce action positionally break when its signature changes: in 2.5.0, appwrite/appwrite#14423 moved `membershipId` to last, and cloud's `Organization/Http/Memberships/Create.php` needed the same order in this PR (appwrite-labs/cloud#6517).

### Generate

1. `gh workflow run specs.yml -R appwrite-labs/cloud --ref main -f version=X.Y.x -f server-ce-version=X.Y.Z`, with `--ref specs-X.Y.x` for a patch. The `Pin appwrite/server-ce` step requires the release tag; check that its `composer show` output names `X.Y.Z`. It generates the spec and SDK examples and opens `feat: API specs update for version X.Y.x` on `appwrite/specs` from `feat-X.Y.x-specs`.
2. `gh workflow run specs.yml -R appwrite-labs/cloud --ref main -f version=latest` to refresh `specs/latest`.
3. Review and merge both `appwrite/specs` PRs, then add the `X.Y.x` row to the **Available Versions** table in its README (#117 did this for 2.1.x and 2.2.x). The workflow opens them as `appwrite-specifications[bot]`, which has no write access to `appwrite/specs`, so the review bot only comments (even at Tier S) and never approves, and the merge stays blocked. Reopen each from a maintainer account on the same commit (`gh api repos/appwrite/specs/git/refs -f ref=refs/heads/<branch> -f sha=<head sha>`, then `gh pr create -R appwrite/specs --base main --head <branch>`), close the bot's PR with a link, and merge once the bot approves the new one.

`latest` is regenerated whenever the API changes. `X.Y.x` is regenerated for each `X.Y` patch until the next minor ships, then it is frozen; a patch skips the cloud PR's version choice, since `X.Y.x` is already listed.

### Release line branch

Cloud `main` follows `server-ce` `main`, so within days of `X.Y.0` it calls code no `X.Y` tag has, and the CLI no longer boots once the job pins the tag. The 2.8.1 run from `main` died nine days after 2.8.0 on `Undefined constant Appwrite\SDK\ContentType::EVENT_STREAM`. Cloud keeps one branch per release line for that reason.

- After the `X.Y.0` run in step 1 succeeds, create `specs-X.Y.x` at the cloud commit it ran on: `gh api repos/appwrite-labs/cloud/git/refs -f ref=refs/heads/specs-X.Y.x -f sha=<the run's head sha>`.
- A patch runs step 1 from that branch. The branch carries its own copy of `specs.yml`, so it needs no cloud PR.
- A cloud fix the `X.Y.x` spec needs is cherry-picked onto the branch with `git cherry-pick -x`. Nothing else goes on it: a cloud route added after `X.Y.0` belongs in `latest`.
- Step 2 still runs from `main`.

## Website and docs

appwrite.io, its docs, the API reference and the [changelog](https://appwrite.io/changelog) are all served from the console in [`apps/console`](../apps/console). Prepare one PR per release under `apps/console/`, named `docs(console): Appwrite X.Y.Z release`, while the `X.Y.x` → `main` PR is under review, so it can be approved and merged shortly after the tag. #14258 is the 2.4.0 example. Merging it deploys staging; production follows an `apps/console/<version>` tag (tags only; GitHub Releases on this repository belong to the server). The console is tagged often, so before tagging check that the newest tag doesn't already contain the merge (`git merge-base --is-ancestor <merge> apps/console/<latest>`), and otherwise tag the next number.

`apps/console/scripts/release-self-hosted.ts` makes the edits. Run it from `apps/console` on a branch off `main`:

```
bun run release:self-hosted X.Y.Z --notes=<reviewed-notes.md> --appwrite=<appwrite checkout>
bun run release:self-hosted X.Y.Z --specs  # after the appwrite/specs PR for X.Y.x merged
```

`--notes` defaults to the published GitHub Release, `--appwrite` to `APPWRITE_REPO` or the enclosing repository (pass a checkout of the release commit when `main` has moved past it), and the changelog date to today (`--date`). The first run:

- bumps `appwrite/appwrite:X.Y.Z` in the install snippets on the installation and databases pages
- replaces the updates page's single upgrade section (anchor `#upgrading-to-latest`) with `# Upgrading to X.Y.Z`: the oldest version that upgrades in one step, read from `Migration::$versions`, the upgrade and `migrate` commands, the prose from the notes' Upgrade section, and the moved example tag
- copies the previous version's rows in both SDK compatibility tables to `X.Y.Z`
- creates the changelog entry `src/content/changelog/entries/YYYY-MM-DD.markdoc` from the notes' Highlights, linking to the GitHub Release
- regenerates the compose generator data (`composeData.ts`), including the ClickHouse and MongoDB helper files, from the appwrite checkout, after checking that its `APP_VERSION_STABLE` is `X.Y.Z`

`--specs` moves the `@appwrite.io/specs` pin to `appwrite/specs` `main`, fails if that commit has no `specs/X.Y.x`, and regenerates the reference `versions.ts`. It runs last because it needs the specs PR merged (see [Specs](#specs)). A new version widens the reference version type, which changes the text of any baselined console type error that names it; run `bun run lint:types --against origin/main` and fix what it reports before pushing (see `apps/console/AGENTS.md`).

What stays manual:

- the changelog cover at `public/images/changelog/YYYY-MM-DD.avif`, and the entry's `tags`
- SDK versions in the new compatibility rows, when SDKs were released for `X.Y.Z`
- rows on the environment variables page, for anything the notes' Removed or Upgrade sections list
- `docker compose config` on the generated compose combinations

`grep -rn '<previous-version>' src/content/docs/advanced/self-hosting src/lib/docs` finds anything still pinned to the old release.

Screenshots go in the PR description so a reviewer can approve without a local build. Run the dev server and use Playwright to capture the version picker, a page of the new reference version, the changelog entry, the upgrade section and the compose generator. Upload them with the PR itself so the links outlive the branch: reference each file in the body as `![alt](./<name>.png)` and pass `--attach './<name>.png#<alt>'` to `gh pr create` or `gh pr edit` (gh ≥ 2.100), which rewrites the references to uploaded asset URLs. Open the PR afterwards and confirm every image loads. Do not host screenshots on a branch. Also include a route smoke-test table (reference pages for the new and previous two versions return 200).

## Self-hosted RC / final

A release is not ready until a **fresh install** and an **upgrade from the previous stable** both work with realistic data. Previous baseline = highest stable semver tag lower than the target (ignore RC/beta/alpha; prefer `git ls-remote --tags origin`).

**Fresh install:** `docker compose down -v` then `up -d --force-recreate --build --wait`. Check `docker compose ps` / logs for crash loops, missing env, failed workers. Hit `/v1/health/version` on the public port. Run unit tests, `tests/e2e/General`, and service e2e. Exercise console users, projects, databases/rows, storage, and (when in scope) functions/sites through public APIs — not empty-stack health checks alone.

**Upgrade:** install the previous stable image, seed broad data (empty values, long strings, relationships, mixed permissions), keep volumes, switch to the target image, run migrate. Migration must complete, be idempotent, and preserve seeded data through public API reads/writes. Install it on non-default ports with a `docker-compose.override.yml`, so the upgrade also shows that both are kept. On a production `.env`, an Appwrite→Appwrite migration between projects on the same instance needs the stack's subnet in `_APP_ALLOWED_INTERNAL_ADDRESSES`.

**Isolate gate stacks.** The installer's compose file is written for one Appwrite per host, so a gate stack next to a running dev or Cloud stack silently talks to it. In 2.7.0 that crashed the upgraded API against the other stack's Postgres (`relation "appwrite._console__metadata" does not exist`) and sent half the gate's requests to the other stack. Run the installer and `upgrade` with `--no-start=true` and `-e COMPOSE_PROJECT_NAME=<project>`, then add a `docker-compose.override.yml`, regenerated after `upgrade`, that:

- renames every network to `<project>_<network>`, since `appwrite`, `gateway`, `browser` and `runtimes` have fixed names, and sets `_APP_COMPUTE_RUNTIMES_NETWORK` to match
- replaces Traefik's `--providers.docker.constraints` with ``Label(`com.docker.compose.project`,`<project>`)``, since `traefik.constraint-label-stack=appwrite` is on every Appwrite stack
- resets each `container_name` (`!reset null`) and re-adds the old name as a network alias
- moves the published ports, including `_APP_MQTT_PORT` and `_APP_MQTT_WSS_PORT`

The executor is still addressed as `exc1` through the Docker socket, so afterwards check that no other stack's `exc1` was attached to the gate's networks (`docker inspect exc1`). A gate image tagged locally as `appwrite/appwrite:X.Y.Z` must be untagged before publishing, so nothing on the host runs it in place of the published image.

**Metadata:** `bin/release check X.Y.Z --ref=<tested-sha>` passes, and the console PR is ready. For public API breaks: request filters in `src/Appwrite/Utopia/Request/Filters/V*.php`, response filters in `src/Appwrite/Utopia/Response/Filters/V*.php`, registered in [`app/controllers/general.php`](../app/controllers/general.php) for `x-appwrite-response-format`. Unit-test filters under `tests/unit/Utopia/{Request,Response}/Filters`; add e2e with that header when routing, auth, or persistence is involved.

Do not approve an RC/final until both gates pass, metadata matches the target, and unintended public breaks have filters (or the owner documents the break on the changelog).
