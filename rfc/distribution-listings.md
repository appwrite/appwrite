# RFC: Distribution listings, store presence, Git triggers and Edge builds

Status: draft · Last updated: 2026-12-03 · Follow-up to the Distribution stack (#15916 to #16294, Console #15960 to #16298)

## Summary

The Distribution stack builds, signs and submits mobile apps. This plan makes four changes before it ships:

1. **Names.** `target` collides with Messaging targets (`targets` collection, `Models.Target`, `users.[userId].targets.*`). It becomes **listing**: one store presence of an app. Today's per-locale `listing` becomes a **localization** of a listing. `app` stays.
2. **Store presence.** Distribution handles everything a developer otherwise fills in by hand in App Store Connect and Play Console: listing text in every language, machine translation, screenshots and previews, categories, ratings, privacy forms, review details, testers, pricing and availability. Where a store has an API, Appwrite writes to it. Where it has none, Appwrite drafts the answers, guides the developer through the Console steps and blocks production until they are confirmed.
3. **Git triggers.** Each listing chooses whether it builds on push, tag or provider release, each with its own pattern.
4. **Cloud on Edge.** Cloud builds run on the orchestrator jobs service inside each Edge region, as Function and Site builds already do. Builds go through a backend interface, and Edge gains a trusted plane for signing.

The renames land in place through the existing stack, so reviewers never see the old names. Everything else lands as new pull requests on top.

## 1. Names

### 1.1 Decisions

| Concept | Old | New |
|---|---|---|
| A mobile product | app (`distributionApps`) | unchanged |
| One store presence of an app: platform, bundle or package id, connection, signing identity, track, build settings, triggers | target (`distributionTargets`) | **listing** (`distributionListings`) |
| Store text and assets for one locale | listing (`distributionListings`, keyed by app, platform and locale) | **localization** (`distributionLocalizations`, keyed by listing and locale) |

A localization now belongs to a listing, not to an app and platform. An app with two Play listings (for example a free and a paid package) gets two independent sets of localizations, which the old key could not express.

Android `targetSdkVersion` and iOS deployment target keep their platform names: check codes `target_sdk_too_low`, `deployment_target_too_low` and `Checks::TARGET_SDK` are unchanged.

Scopes are unaffected: no shipped scope names a target (`distribution.read`, `distribution.write`, `distribution.credentials.*`, `distribution.submissions.*`), so `scopes/lock.json` does not change.

### 1.2 Rename map

| Kind | Old | New |
|---|---|---|
| Collection | `distributionTargets` | `distributionListings` |
| Collection | `distributionListings` | `distributionLocalizations` |
| Foreign keys | `targetId`, `targetInternalId` on builds, artifacts, submissions | `listingId`, `listingInternalId` |
| Foreign keys | `appId`, `appInternalId`, `platform` on localizations | `listingId`, `listingInternalId` (app ids kept for queries) |
| Routes | `/v1/distribution/apps/:appId/targets[/:targetId]` | `/v1/distribution/apps/:appId/listings[/:listingId]` |
| Routes | `/v1/distribution/apps/:appId/listings[/:listingId][/screenshots/:screenshotId]` | `/v1/distribution/apps/:appId/listings/:listingId/localizations[/:localizationId][/assets/:assetId]` |
| Route | `/v1/distribution/webhooks/apple/:connectionId/:targetId` | `/v1/distribution/webhooks/apple/:connectionId/:listingId` |
| Action directories | `Http/Distribution/Apps/Targets/*`, `Apps/Listings/*`, `Apps/Listings/Screenshots/*` | `Apps/Listings/*`, `Apps/Listings/Localizations/*`, `Apps/Listings/Localizations/Assets/*` |
| SDK methods | `createTarget`, `getTarget`, `updateTarget`, `deleteTarget`, `listTargets` | `createListing`, `getListing`, `updateListing`, `deleteListing`, `listListings` |
| SDK methods | `createListing`, `getListing`, `updateListing`, `deleteListing`, `listListings`, `createListingScreenshot`, `deleteListingScreenshot` | `createLocalization`, `getLocalization`, `updateLocalization`, `deleteLocalization`, `listLocalizations`, `createLocalizationAsset`, `deleteLocalizationAsset` |
| Models | `distributionTarget`, `distributionTargetList` | `distributionListing`, `distributionListingList` |
| Models | `distributionListing`, `distributionListingList` | `distributionLocalization`, `distributionLocalizationList` |
| Errors | `distribution_target_not_found`, `_already_exists`, `_in_use` | `distribution_listing_not_found`, `_already_exists`, `_in_use` |
| Errors | `distribution_listing_*` | `distribution_localization_*` |
| Events | `distributionApps.[appId].targets.[targetId].*` | `distributionApps.[appId].listings.[listingId].*` |
| Events | `distributionApps.[appId].listings.[listingId].*` | `distributionApps.[appId].listings.[listingId].localizations.[localizationId].*` |
| Audits | `distribution.target.*`, `distribution.listing.*` | `distribution.listing.*`, `distribution.localization.*` |
| Query validators | `DistributionTargets`, `DistributionListings` | `DistributionListings`, `DistributionLocalizations` |
| Domain library | `Listings` (localization sync) | `Localizations`; listing logic moves to `Listings` |
| Console routes | `distribution.$appId.targets`, `stores/$appId` | `distribution.$appId.listings`; the leftover `stores` route goes |
| Console components | `CreateTarget`, `TargetCard`, `TargetFields`, `target-options.ts`, `PublishTargets`, `TargetReadiness`, `TargetSubmissions` | `CreateListing`, `ListingCard`, `ListingFields`, `listing-options.ts`, `PublishListings`, `ListingReadiness`, `ListingSubmissions` |

Console copy stops sharing the `t('Target')` and `t('Targets')` keys with Messaging.

### 1.3 How the rename lands

Nothing has shipped, so there is no data migration: `Migration/Version/V25.php` creates the collections under their new names.

Each branch renames what it introduces, bottom up, and the change propagates by merging each branch into the next (never rebasing):

- `feat-distribution-registry`: collections, attributes, indexes, models, errors, events, audits, the Rust collection list.
- `feat-distribution-apps` and later route branches: action directories, routes, params, SDK methods, query validators.
- `feat-distribution-store-listings` and `feat-distribution-listings`: the localization rename and the nesting under listings.
- The VCS, webhook, submissions, checks, leases and deletes branches: their own references.
- Console `shell`, `flows`, `sdk`: routes, components, copy, then a new SDK preview pin from the top server branch.

A rename script with an explicit old-to-new map runs on each branch over the files that branch adds, so later branches only rename their own additions after merging the renamed base. Tests are renamed with the code they cover.

## 2. Git triggers

### 2.1 Today

Triggers live on the app (`providerBranch`, `providerBranches`, `providerTags`, `providerPaths`, `providerDeployments`), so a push builds every target of the app. `Push::skip()` handles branch and tag pushes. GitLab tag pushes (`Tag Push Hook`) and Bitbucket tag changes are ignored, no provider sends release events, and `Submissions::automate()` also submits manual builds, against the documented behaviour of `automatic`.

### 2.2 Model

The repository link stays on the app: `installationId`, `repositoryId`, `providerRootDirectory`, `providerPaths`, `providerSilentMode`, `providerComments`, `providerStatuses`, and `providerBranch` as the default branch for manual builds.

Each listing gains:

| Attribute | Type | Meaning |
|---|---|---|
| `triggers` | array of `DistributionTrigger` (`push`, `tag`, `release`) | Which Git events build this listing. Empty means Git never builds it |
| `branches` | array of globs | Branches that build on `push`. Empty means the app's `providerBranch` |
| `tags` | array of globs | Tags that build on `tag`. Empty means every tag |
| `prereleases` | bool | Whether a prerelease builds on `release` |

`providerBranches`, `providerTags` and `providerDeployments` leave the app.

`DistributionVersionStrategy` gains `tag`: the version name comes from the tag or release name, a leading `v` stripped, and the build is refused if the result is not a valid store version. `automatic` and `manual` are unchanged.

### 2.3 Events

- `packages/vcs` adds `EVENT_RELEASE` to GitHub (`release`, action `published`), GitLab (`Release Hook`, action `create`) and Gitea (`release`, action `published`). The parsed payload carries tag, name, body, prerelease flag and the commit the tag resolves to. Bitbucket has no releases.
- GitLab `Tag Push Hook` and Bitbucket tag changes are parsed into the existing tag push.
- Webhook subscriptions add release events: GitHub App event list (self-hosted setup docs and Cloud's GitHub App settings), GitLab `releases_events`, Gitea `release`.
- A build id hashes the listing, the commit and the version name, so a tag push and the release of the same tag produce one build when both triggers are on.
- A `release` trigger also creates or updates the Distribution release for that version, with the provider release body as the source-locale notes, and attaches the build.
- `Submissions::automate()` submits only builds with `trigger = vcs`.

## 3. Store presence

### 3.1 Coverage

**API** means Appwrite writes it to the store. **Guided** means the store offers no API: Appwrite drafts the answers, links the exact Console page, records confirmation and treats it as stale when its inputs change.

| Area | App Store | Google Play | Today |
|---|---|---|---|
| Listing text per locale | API: `appInfoLocalizations`, `appStoreVersionLocalizations` | API: `edits.listings` | Built |
| Release notes per locale | API: `whatsNew`, TestFlight `betaBuildLocalizations` | API: track release notes | Built |
| Machine translation | Appwrite | Appwrite | New |
| Screenshots per device class | API: App Asset Library | API: `edits.images` | Upload built; capture and framing new |
| App previews, promo video | API: app preview sets | API: listing `video` | New |
| Icon, feature graphic, TV banner | From the binary | API: `edits.images` | Built |
| Categories | API: `appInfos` primary and secondary | Guided | New |
| Contact details, default language | API: review details, `appInfos` | API: `edits.details` | New |
| Pricing and availability | API: price schedules, territory availability | Guided | New |
| Copyright | API: `appStoreVersions.copyright` | n/a | New |
| Age rating | API: `ageRatingDeclarations` | Guided: IARC questionnaire | New |
| Privacy | Guided: privacy labels | API: Data safety CSV | New |
| Target audience, ads, app access, sensitive permissions, government, financial, health and news declarations | n/a | Guided | New |
| App Review details, demo account | API: `appStoreReviewDetails` | Guided: app access | New |
| Export compliance | API: encryption declarations | n/a | Partial (`usesNonExemptEncryption = false` only) |
| Testers | API: TestFlight beta groups and testers | API: `edits.testers` (Google Groups) | New |
| In-app products, subscriptions | API | API | Later phase |

Every API mapping in this table is verified against the current vendor reference in spike S1 before its adapter is written.

### 3.2 Declarations

A **declaration** is one store form for one listing. Collection `distributionDeclarations`:

| Attribute | Type | Meaning |
|---|---|---|
| `appId`, `appInternalId`, `listingId`, `listingInternalId` | string | Owner |
| `type` | `DistributionDeclarationType` | `categories`, `contact`, `pricing`, `availability`, `copyright`, `ageRating`, `contentRating`, `privacy`, `dataSafety`, `targetAudience`, `ads`, `appAccess`, `permissions`, `exportCompliance`, `review`, `government`, `financial`, `health`, `news` |
| `answers` | JSON | The developer's answers, validated by the type's schema |
| `suggestions` | JSON | Answers drafted from the latest inspection |
| `mode` | `DistributionDeclarationMode` (`api`, `guided`) | Set by platform and type, never by the caller |
| `status` | `DistributionDeclarationStatus` (`draft`, `ready`, `synced`, `confirmed`, `stale`) | `synced` for API types after a store write; `confirmed` for guided types after the developer says the Console step is done |
| `inputs` | string | Hash of the inspection facts the answers depend on |
| `syncedAt`, `confirmedAt` | datetime | Last store write, last confirmation |
| `revision` | integer | Optimistic concurrency, as localizations do |

Unique index on `(listingInternalId, type)`. Each type has a schema class under `src/Appwrite/Distribution/Declaration/` (for example `Declaration\DataSafety`, `Declaration\AgeRating`) that validates `answers` and renders the store payload (the Data safety CSV, the Apple age-rating attributes) or the guided steps.

Routes, all under `/v1/distribution/apps/:appId/listings/:listingId/declarations`:

| Verb | Path | File | SDK |
|---|---|---|---|
| POST | `/declarations` | `Declarations/Create.php` | `createDeclaration` |
| GET | `/declarations` | `Declarations/XList.php` | `listDeclarations` |
| GET | `/declarations/:declarationId` | `Declarations/Get.php` | `getDeclaration` |
| PATCH | `/declarations/:declarationId` | `Declarations/Update.php` | `updateDeclaration` |
| PATCH | `/declarations/:declarationId/status` | `Declarations/Status/Update.php` | `updateDeclarationStatus` (confirm a guided step) |
| DELETE | `/declarations/:declarationId` | `Declarations/Delete.php` | `deleteDeclaration` |

Suggestions come from the inspect job, which already reads the manifest and `Info.plist`. It also records:

- Android: permissions, foreground service types, and SDKs detected by package (Firebase Analytics and Crashlytics, AdMob, Play Billing and similar). These drive `dataSafety`, `permissions` and `ads`.
- iOS: usage-description keys, `PrivacyInfo.xcprivacy` privacy manifests (app and SDKs) and the encryption key. These drive `privacy`, `exportCompliance` and `review`.

When a new inspection changes a declaration's `inputs`, a `synced` or `confirmed` declaration becomes `stale`.

Preflight adds `declaration_missing`, `declaration_unconfirmed` and `declaration_stale`. They block the production track and warn on testing tracks, replacing today's `data_safety_missing`, `privacy_labels_missing` and `export_compliance_missing` warnings.

API declarations sync in the submission's release step, after localizations and before review submission. A store refusal fails the submission with the store's message.

### 3.3 Localizations

`distributionLocalizations` keeps `locale`, `fields`, `revision`, and gains:

| Attribute | Type | Meaning |
|---|---|---|
| `assets` | JSON list | Today's `screenshots`, widened to `kind` (`screenshot`, `preview`, `icon`, `featureGraphic`, `tvBanner`), `set`, `order`, storage path, size, dimensions, digest, `aiGeneratedState` |
| `captions` | JSON | Caption text per screenshot `order`, used by framing |
| `aliasOf` | string | Another locale whose fields and assets this one reuses (`en-GB` from `en-US`); never written through |
| `origins` | JSON | Per field: `source`, `manual` or `machine` |
| `sources` | JSON | Per machine-translated field: hash of the source text it was translated from |

Fields per platform extend with the new API-backed items that are per locale (Play `video`; Apple preview sets).

A listing gains `sourceLocale`, `glossary` (terms kept untranslated, the app name always included) and `style` (tone instructions).

Importing an existing app: `POST .../listings/:listingId/imports` (`Imports/Create.php`, `createImport`) reads the store's current localizations, assets and API declarations into Appwrite, so an app already on the stores starts from its live listing.

### 3.4 Translation

`POST .../listings/:listingId/translations` (`Translations/Create.php`, `createTranslation`) takes `locales` (empty means every non-alias locale), `fields` (empty means all) and `force`, and queues a job on a new `distribution-listings` worker (queue `v1-distribution-listings`), which also runs imports and framing dispatch.

Rules:

- Translate from `sourceLocale`. A field is retranslated only when its source hash differs from `sources[field]`, and only if its origin is `machine`. `force` also overwrites `manual` fields.
- Keep store limits (Apple name 30, subtitle 30, keywords 100 bytes, promotional text 170, description 4000; Play title 30, short description 80, full description 4000). One retry with the limit restated; a field still over the limit is left unchanged and reported, never truncated.
- Keep `glossary` terms and structure (headings, bullets, line breaks).
- Never write an alias locale.
- Release notes translate per release from the source-locale notes, into every locale the release's listings carry.

Translation runs through `packages/agents`, configured by `_APP_DISTRIBUTION_TRANSLATION_PROVIDER`, `_APP_DISTRIBUTION_TRANSLATION_MODEL` and `_APP_DISTRIBUTION_TRANSLATION_KEY`. Unset means translation is disabled and the route returns `distribution_translation_disabled`. Usage metric `distribution.translations.characters`.

### 3.5 Screenshots

- **Upload:** today's chunked asset upload, per localization.
- **Framing:** a trusted tools job (`frame.sh` in `distribution-tools`) places each raw screenshot in a device frame, draws the locale's caption, and writes every size the store needs for that device class. Frame templates ship in the image; output replaces the localization's framed assets and keeps the raw ones.
- **Capture:** a listing's `capture` setting names a UI test (Xcode scheme and test plan, or an Android instrumentation class), the devices and the locales. Both platforms capture on the macOS runners through a new lease kind `capture`: the iOS simulator for iOS, the Android emulator (arm64 on Apple silicon) for Android, because the Linux build pools have no nested virtualization configured. The test writes PNGs named `NN_name.png`; the agent uploads them as raw assets, then framing runs.

Capture is the last phase; upload and framing ship first.

## 4. Build backend

### 4.1 Today

`Appwrite\Distribution\Builds` takes two concrete `OpenRuntimes\Orchestrator\Jobs` clients as private properties. iOS is a hard-coded branch to the runner pool in `create()`, `dispatch()`, `running()` and `cancel()`. The worker's handlers take OpenRuntimes callback types, and the worker scope builds `new Builds(...)` directly instead of through `distributionBuildsFactory`.

### 4.2 Change

- `Appwrite\Distribution\Build\Backend` interface: `submit(Build\Job $job): void`, `status(string $id): Build\State`, `cancel(string $id): void`.
- `Build\Job` is a readonly value object: image, command, CPU, memory, timeout, environment, inputs, outputs, callback key, placement key. `payload()`, `inspection()` and `signing()` build it.
- `Build\Backend\Orchestrator` wraps `Jobs`, maps 409 to success and 404 to gone, and owns the `JobState`, `DeadlineExceeded` and `-1` exit rules. `Build\Backend\Pool` wraps the lease protocol.
- `Build\Event` (start, log, exit, complete, artifact) is what the worker handles. `/v1/distribution/events` maps orchestrator CloudEvents to it; `Leases::event()` already produces the same shape.
- DI resource `distributionBackends` maps `Build\Runner` and plane (`untrusted`, `trusted`) to a backend. The worker scope builds `Builds` through the factory.

Cloud then rebinds backends without subclassing private internals.

## 5. Cloud: builds on Edge

Cloud does not build through an Edge API. Function and Site builds run on the orchestrator jobs service deployed in each Edge region (`<region>.jobs.appwrite.systems`, namespace `orchestrator-jobs`, node pool `edge-builds`), and Edge itself refuses builds. Distribution's Android jobs use the same service: `_APP_DISTRIBUTION_JOBS_HOST` points at it and callbacks return through the region's public Cloud hostname.

Changes in `application-configuration` and `infrastructure`:

1. **Trusted plane.** A second orchestrator release per region for sign, inspect and framing jobs: its own namespace, API key, storage key limited to the Distribution bucket, a CiliumNetworkPolicy with no public egress, pod-security exceptions for the new namespace, and a small dedicated node pool. Cloud sets `_APP_DISTRIBUTION_SIGNING_JOBS_HOST` and its secret to it. Until it exists, the signing host must not fall back to the shared one.
2. **Build capacity.** Android builds start on the shared `edge-builds` release. Node selection is per release, so a dedicated or non-overcommitted pool for Gradle needs a third release; decide after measuring build times. Staging has no build pool and needs one for representative numbers.
3. **Images.** `distribution-android` and `distribution-tools` are pulled without a pull secret today, so they must be public, or the releases get one.
4. **Cache affinity.** Send the listing id as `placementKey` so repeat builds land on nodes with a warm Gradle cache. The orchestrator PHP SDK (2.2.0) lacks `placementKey`; it needs a release.
5. **macOS fleet.** Not in any repository yet. The runner agent and VM recipe are in `appwrite/distribution-runner`; hosting is a separate infrastructure decision.

Cloud code adds the `distribution-listings` worker on its broker pools, patches for `distributionDeclarations` and the renamed collections, translation metering, and the trusted-plane environment.

## 6. Delivery

### 6.1 Renames in place

As section 1.3, across the 27 server and 3 Console branches. CI runs on every branch after propagation.

### 6.2 New server pull requests, stacked on `feat-distribution-hardening`

| Branch | Scope |
|---|---|
| `feat-distribution-triggers` | Per-listing triggers, release events in `packages/vcs`, GitLab and Bitbucket tags, version from tag, automatic submission for Git builds only |
| `refactor-distribution-backend` | `Build\Backend`, `Build\Job`, `Build\Event`, `distributionBackends`, factory in the worker scope |
| `feat-distribution-declarations` | Collection, routes, schemas, inspection facts, suggestions, preflight codes |
| `feat-distribution-store-apple-presence` | Apple adapter: categories, contact, pricing, availability, copyright, age rating, review details, encryption, previews, testers |
| `feat-distribution-store-google-presence` | Google adapter: details, video, Data safety, testers |
| `feat-distribution-imports` | Import of live store metadata |
| `feat-distribution-translations` | `distribution-listings` worker, translation route, localization origins and hashes |
| `feat-distribution-screenshots` | Captions, framing job, capture lease kind |
| `feat-distribution-products` | In-app products and subscriptions (later phase) |

Each extends the store mocks in `Modules/Mock` for the endpoints it calls; tests never call Apple or Google.

### 6.3 Other repositories

- **Console:** the rename, then per-listing triggers, a store-presence area per listing (localizations with translation state per field, assets and framing preview, a declaration wizard per type with suggestions, Console deep links and confirmation), and imports.
- **`appwrite/distribution-runner`:** `frame.sh` and device frames in the tools image; inspection facts (permissions, SDKs, privacy manifests); capture lanes for the iOS simulator and the Android emulator; the `capture` lease kind in the agent.
- **Cloud:** as section 5.
- **`application-configuration` and `infrastructure`:** as section 5.

## 7. Spikes and open questions

| Id | Question |
|---|---|
| S1 | Verify every API mapping in section 3.1 against current App Store Connect and Play Developer references, in particular Play Data safety upload, Play `edits.details`, Apple age rating and pricing schedules |
| S2 | Whether a GitHub App installation already granted gets release events without re-consent, and what self-hosted admins must change |
| S3 | Android emulator capture on the macOS runners: boot time, licensing, and image size in the VM recipe |
| S4 | Translation quality and cost per locale on the chosen default model, and whether Cloud bills it |
| S5 | Build times on the shared `edge-builds` pool with 3x overcommit, to decide on a dedicated release |
