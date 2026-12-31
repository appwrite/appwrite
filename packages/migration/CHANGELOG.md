# Changelog

## 4.0.0 (unreleased)

### Breaking changes

- `Target::call()` no longer follows redirects; a 3xx response throws. `setFollowRedirects(true)` restores following.
  Requests are limited to `http` and `https`, redirects included.
- The Appwrite source's SDK client is `Sources\Appwrite\Client`, a subclass of the SDK client, and it never follows
  redirects: a 3xx response throws, except for `location` responses, which return the redirect target.
- Requires `appwrite/appwrite` `^30.4.0` and no longer requires `utopia-php/dsn`, which nothing used.
- Requires `utopia-php/database` `^10.6.3` and `utopia-php/query` `^0.8.0`.

### Added

- `Sources\Appwrite::report()` takes a `timeout`. A report that runs out of time returns the counts it finished and names
  the other requested resources under `incomplete`.
- `NHost::getDatabaseHost()` returns the Postgres host the source connects to (Supabase returns its configured host),
  so a caller can check where it resolves before connecting.
- `NHost::setDatabaseAddress()` connects to the database host on a given address (libpq `hostaddr`), so the
  connection lands on the address a caller checked. `NHost::getDatabaseDsn()` returns the DSN it connects with.
- `Target::setDestinations()` confines a target's requests to a `Utopia\Client\Destinations`. Each connection and
  redirect hop is checked against the address it actually reached, so DNS cannot answer differently between a check
  and the connection. The Appwrite source applies it to its SDK client too. Unset, requests connect anywhere.
- `Target::setResolver()` pins each request to the addresses a resolver returns as `CURLOPT_RESOLVE` entries, and
  keeps pinned requests off proxies. The Appwrite source applies it to its SDK client too.
- Appwrite to Appwrite migrations carry what sdk-for-php 30.4 can write: membership IDs, topic `qos` and `expiry`,
  the reply-to address of scheduled emails, the Android channel of scheduled pushes, the password-pwned,
  password-rotation and passkey policies, and project environments as the new `project-environment` resource.
- `Destinations\Appwrite::setRuntimes()` names the runtime versions the destination no longer offers for functions and
  for sites, each with the version to create them on instead. A function or site on one of them is created on its
  replacement, so its deployments build there, and a warning names both versions. Unset, every version is sent as is.

### Fixed

- The Appwrite source exports every bucket, function variable and site variable. It read only the first page of each
  list, so a migration left out anything after the 25th, and the files in those buckets, and still reported success.
- The Appwrite destination imports a bucket whose maximum file size its destination refuses with the destination's
  limit, and a function or site whose build or runtime specification its destination does not offer with the
  destination's default, instead of failing it and every file, variable and deployment that belongs to it. A project
  keeps both when its plan changes, so copying it across plans hit this. Each change is recorded as a warning naming
  what was asked for. Specifications are listed once per run, and a destination that cannot list them is sent the
  specification as before.
- The Appwrite destination skips an index whose column is not in the table and records a warning naming both, instead of
  failing the migration. A source can keep such an index after its column is gone. A column that fails to import still
  fails the migration with its own error.
- The Appwrite destination creates every site with its own framework. SvelteKit and Jaspr sites were created as `other`,
  which refuses the `ssr` adapter, so server-rendered ones failed with every variable and deployment that belongs to
  them, and static SvelteKit sites changed framework. A framework the SDK does not know now fails the site instead of
  becoming `other`.
- The CSV destination prefixes string values that start with `=`, `+`, `-`, `@`, a tab or a carriage return with a
  single quote, so spreadsheet applications do not evaluate them as formulas. Numbers, booleans and arrays are
  written as before. The CSV source strips the quote again, so exports import back unchanged.

## 3.1.2

3.1.2 reverses the 3.0.0 notes below on `Aborted`, `markAborted()` and finalizing with `success()`.

### Breaking changes

- Requires `utopia-php/database` `^8.1.2` (3.1.1 requires `^8.0`), which moved the update models into the namespace
  of the model they update.
- Provisioning ownership fencing is removed. The Appwrite destination tracks a database's lifecycle with `status`
  alone again, but recovers incomplete databases differently from 2.x.
  - `Destinations\Appwrite\ProvisioningOwner` is removed.
  - `Destinations\Appwrite::__construct()` no longer takes `owner`, `getRecoverableOwner` or `provisioningLease`, and
    `Destinations\Appwrite::DEFAULT_PROVISIONING_LEASE` is removed. `onDuplicate` and the arguments after it move up
    two places for positional callers.
  - The destination no longer reads or writes the `migrationId` and `migrationAttemptId` database attributes.
  - A `provisioning` or `failed` database is recovered by the next run at once, without owner attestation or a lease
    wait. It is always overwritten from the source, whatever `OnDuplicate` is and whatever the timestamps say. 2.1.0
    forced the overwrite only for a `failed` database and never under `OnDuplicate::Fail`; it skipped a
    `provisioning` database whose spec matched the source and only re-enrolled it for the `ready` flip.
- The standalone CLI no longer accepts `--migration-id`, `--migration-attempt-id`, `--recover-migration-id`,
  `--recover-migration-attempt-id` or `-h`/`--help`. `MigrationCLI::__construct(array $arguments)` and
  `MigrationCLI::getHelp()` are removed.
- `Destinations\Appwrite::run()` finalizes again, as in 2.x: once the transfer returns it flips the databases it
  provisioned to `ready`, then runs the overwrite orphan sweep.
  - `success()`, `error()` and `cleanUp()` are no-op lifecycle hooks again. Callers no longer call `success()` to
    finalize, and `cleanUp()` no longer reports a skipped `success()`.
  - A failed `ready` flip is recorded with `addError()`, and the sweep still runs.
  - The orphan sweep stops at the first table that fails, and `run()` throws that table's database exception as is.
    3.1.1's `success()` tried every table, recorded each failure with `addError()` and threw `Finalization`.
  - `Utopia\Migration\Exception\Finalization` is removed.
- The abort mechanism is removed.
  - `Utopia\Migration\Exception\Aborted` and `Destination::markAborted()` are removed.
  - `Transfer::run()` no longer latches an exception thrown from its progress callback, and the library sources no
    longer rethrow one: each source handles it as in 2.x.

### Concurrency

- The Appwrite destination treats every `provisioning` or `failed` database as abandoned by an earlier run. Callers
  must serialise migrations per destination project. A concurrent run overwrites another run's incomplete databases
  from its own source under any `OnDuplicate`, and may flip them to `ready` before the other run finishes.

## 3.0.0

3.0 is a major release. The breaking changes below all concern the Appwrite destination's lifecycle and the
database library it builds on; read the upgrade notes before you upgrade from 2.x.

### Breaking changes

- Requires `utopia-php/database` 8 (`main` requires `^7.0.0`). The PHP floor is unchanged: `>=8.5`.
- The Appwrite destination records which migration attempt provisions each database.
  - `Destinations\Appwrite::__construct()` takes a `ProvisioningOwner $owner`, made from a stable logical migration
    id and a fresh attempt id for every execution.
  - It also takes a `getRecoverableOwner` callback that attests the terminal owner of an incomplete database.
  - It takes a trailing `int $provisioningLease`, 86400 seconds by default. A negative value is rejected with an
    `InvalidArgumentException`.
  - Owners are written and enforced only where the destination's `databases` metadata declares both owner
    attributes.
- Recovering an incomplete database is gated.
  - A `provisioning` or `failed` database that names an owner is recovered only when `getRecoverableOwner` attests
    that owner.
  - A `provisioning` or `failed` database that names no owner is recovered only once it has not been updated for
    the destination's provisioning lease. A fresher one is refused: `createDatabase()` fails closed with an error
    naming the database, because another migration may still be provisioning it. `provisioningLease: 0` recovers it
    at once, which is how 2.x behaved.
  - The standalone CLI requires `--migration-id` and a fresh `--migration-attempt-id`. Recovering a database that
    names an owner also requires `--recover-migration-id` and `--recover-migration-attempt-id`.
- `Destinations\Appwrite::run()` no longer finalizes.
  - Call `success()` once `run()` has returned, after persisting any claim that must come first, or `error()` for a
    run you will not finalize.
  - `success()` throws `Utopia\Migration\Exception\Finalization` when a step fails. Every step is attempted and
    each failure is also recorded with `addError()`.
  - `cleanUp()` records an error for each database a returned run left unfinalized when neither `success()` nor
    `error()` was called.

### Added

- `Utopia\Migration\Exception\Aborted`. Throw it from a transfer's progress callback to stop the transfer. Every
  library source rethrows it, and `Transfer` ends the run with it.
- `Destination::markAborted()`, a no-op by default. `Transfer` calls it before it rethrows a latched abort. The
  Appwrite destination drops its pending finalization there, so a later `success()` finalizes nothing.

### Fixed

- The transfer cache keys a table by its database's ID and a column, index or row by its database's and table's IDs, so the first tables of two databases no longer share an entry (the second replaced the first, which then got no columns, indexes or rows).
- Imports into a destination whose database metadata has `status` but no owner attributes.
- Recovery of databases left `provisioning` or `failed` without an owner.
- An ownerless database that another migration may still be provisioning is no longer taken over.
- The provisioning fence no longer relies on source timestamps.
- A relationship overwrite keeps the destination's `onDelete` when the source has none.
- One failed ready flip no longer skips the overwrite orphan sweep.
- `success()` after a transfer that ended with an abort finalizes nothing, whatever the source did with the abort.

### Upgrade notes

- **Custom sources.** A `Source` subclass that catches `\Throwable` around its exports should rethrow
  `Utopia\Migration\Exception\Aborted` before recording other errors:
  `} catch (Aborted $abort) { throw $abort; } catch (\Throwable $error) { ... }`. `Transfer::run()` still ends with
  the abort if it does not, but the source keeps exporting until it returns.
- **Callers of `Destinations\Appwrite`:**
  1. After `run()` returns, persist any claim that must come first, then call `success()`.
  2. Catch `Exception\Finalization` from `success()`. Each failure is also in `getErrors()`.
  3. For a run you will not finalize, call `error()` instead.
  4. After catching `Aborted` from `Transfer::run()`, call `error()` (or nothing), never `success()`. Since
     `Transfer` reports the abort to the destination, a mistaken `success()` is harmless.
- **`getRecoverableOwner` is unchanged.** It is now called only for rows that name an owner, so existing callbacks
  need no change.
- **Custom destinations** inherit `markAborted()` as a no-op. Override it only to drop state a later `success()`
  would otherwise commit; `Transfer` calls it with the abort still in flight. It runs only for an abort a source
  recorded and `Transfer` latched — an abort that propagates straight out of `run()` never reaches it.
