# utopia PHP extension

Utopia crates registered as PHP classes. A class the extension registers has no PHP
source; the rest of its package (other classes, a stub for static analysis, tests)
stays in `packages/<name>`.

```sh
cargo build --release -p utopia-extension
php -d extension="$PWD/target/release/libutopia.so" ...   # libutopia.dylib on macOS
```

The Appwrite image builds and loads it:

```sh
docker compose exec appwrite php --ri utopia
```

Built on [ext-php-rs](https://github.com/extphprs/ext-php-rs); it needs `php-config`
and libclang at build time.

## Using it outside Appwrite

The packages it serves (`auth`, `domains`, `emails`, `image`, `user-agent`, `validators`) require
`ext-utopia`, and their `utopia-php/<name>` mirrors ship stubs for the classes it registers. Other
PHP services load the same build from the `appwrite/utopia-extension` image (amd64 and arm64):

```dockerfile
COPY --from=appwrite/utopia-extension:<version> /utopia.so /usr/local/lib/php/utopia.so
RUN apk add --no-cache libheif libstdc++ \
    && echo 'extension=/usr/local/lib/php/utopia.so' > /usr/local/etc/php/conf.d/utopia.ini
```

- **ABI:** PHP 8.5, non-thread-safe, musl (Alpine): `php:8.5-cli-alpine`, `appwrite/base` and
  `appwrite/utopia-base:php-8.5-*` all qualify. A glibc or ZTS PHP cannot load it.
- **Runtime packages:** `libheif` and `libstdc++` are needed for the extension to load at all,
  even if only `Domain` is used. `libheif` installs decoders only; encoding HEIC or AVIF through
  `Utopia\Image` also needs `libheif-plugins-all`.
- **Version:** `<version>` is an Appwrite release, and `phpversion('utopia')` reports it, here and
  in that release's `appwrite/appwrite` image. Every other build reports the crate version, `0.1.0`:
  the `main` tag, a local build, and appwrite-labs/cloud's, which compiles its vendored copy. So a
  package's `"ext-utopia"` constraint has to stay `*` until those builds report a version that
  orders against releases.

- **Tracking main:** a consumer that vendors this repository at a commit and must not compile it
  takes `appwrite/utopia-extension:$(crates/extension/tag.sh)`. The script prints `build-<hash>`, a
  hash of what the build reads (the Cargo workspace and the base image), and every publish from
  `main` also carries that tag.

`.github/workflows/extension.yml` publishes it, smoke-testing each architecture on stock
`php:8.5-cli-alpine` with exactly these packages first.

### Choosing the libraries: `utopia.libraries`

A class the extension registers takes its name over for the whole process, so a Composer copy of
the same class in `vendor/` is never loaded. A service that still ships older PHP copies of some of
these packages registers only the libraries it uses, with `utopia.libraries` in its `utopia.ini`:

```ini
; Edge
extension=/usr/local/lib/php/utopia.so
utopia.libraries = "validators,dsn,user-agent"
```

```ini
; DNS
extension=/usr/local/lib/php/utopia.so
utopia.libraries = "validators,dsn,domains"
```

| Name          | Classes                                                                          |
|---------------|----------------------------------------------------------------------------------|
| `abuse-challenge-types` | `Utopia\Abuse\Challenge\Status`, `Token`, `Result`, `ProofOfWork\Token` and `ProofOfWork\Result` (switchable) |
| `abuse-identity` | `Utopia\Abuse\Challenge\Identity` (switchable) |
| `abuse-result` | `Utopia\Abuse\Result` (switchable) |
| `auth-hashes` | `Utopia\Auth\Hash`, `Utopia\Auth\Hashes\*` (stable)                            |
| `auth`        | Auth enums, OAuth2 values and exceptions, Store and selected proofs (switchable) |
| `balancer`    | `Utopia\Balancer\*`                                                              |
| `compression` | `Utopia\Compression\*`                                                           |
| `database`    | `Utopia\Database\Id`, `Role`, `Permission`, `DateTime`                           |
| `database-validators` | `Utopia\Database\Validator\Key`, `Label`, `UID`, and `validators` with them |
| `detector`    | `Utopia\Detector\*`                                                              |
| `domains`     | `Utopia\Domains\Domain`                                                          |
| `geo`         | `Utopia\Geo\Database`                                                           |
| `http-router` | `Utopia\Http\Router`                                                             |
| `dsn`         | `Utopia\DSN\DSN`                                                                 |
| `emails`      | `Utopia\Emails\Email`, and `domains` with it                                     |
| `emails-validators` | `Utopia\Emails\Validator\*`, and `validators` with them                         |
| `image`       | `Utopia\Image\Canvas`, `Utopia\Image\Font`                                       |
| `locale`      | `Utopia\Locale\Locale`                                                           |
| `query`       | Stable query classes listed below |
| `query-types` | `Utopia\Query\StringLiteral` and 27 other enums, 43 readonly classes, seven interfaces and three exceptions (switchable, includes `query`) |
| `system`      | `Utopia\System\System`                                                           |
| `user-agent`  | `Utopia\UserAgent\UserAgent`                                                     |
| `validators`  | `Utopia\Validator\Validator` and every validator of `packages/validators`        |

- With **`utopia.libraries` unset or empty**, PHP registers every stable library.
  Use `_APP_EXTENSION_LIBRARIES` to add switchable libraries such as `auth` and `query-types`.
- With **a nonempty `utopia.libraries` list**, PHP registers the named libraries and their
  dependencies. It ignores `_APP_EXTENSION_LIBRARIES`. Both settings take comma-separated
  library names and ignore surrounding spaces. The old names
  `validators-scalar`, `validators-text`, `validators-network` and `validators-compose` each mean
  `validators`, since each validator extends `Utopia\Validator\Validator`.
- **Dependencies:** `emails` brings `domains`, because `Utopia\Emails\Email` builds a
  `Utopia\Domains\Domain`, and `database-validators` and `emails-validators` bring `validators`,
  whose `Utopia\Validator\Validator` their classes extend. Selecting `query-types` loads `query`.
  Selecting `auth` loads `auth-hashes`. To load the hashes alone, set
  `utopia.libraries = "auth-hashes"`.
- **Unknown names** are skipped with a startup warning that names them
  (`PHP Startup: utopia.libraries: unknown library "…" ignored; …`); the rest of the
  list still applies.
- **When it is read:** once, when PHP loads the extension, from the configuration PHP has parsed by
  then: `php.ini`, the scanned `conf.d` (`PHP_INI_SCAN_DIR`) files and `-d utopia.libraries=…` on
  the command line all work. It is a `PHP_INI_SYSTEM` setting, shown by `ini_get()` and
  `php --ri utopia`; `ini_set()` cannot change it, and changing the file takes a restart. Nothing is
  checked after startup.

## Switching a class on

`Utopia\Image\Canvas`, `Utopia\Image\Font`, `Utopia\DSN\DSN`, `Utopia\Geo\Database`, `Utopia\Locale\Locale`,
`Utopia\UserAgent\UserAgent`, `Utopia\Domains\Domain`, `Utopia\Emails\Email` and its validators
(`Utopia\Emails\Validator\*`), the validators of `packages/validators`, the password hashes of `packages/auth`, every class of
`packages/detector`, `packages/compression` and `packages/balancer`, `Utopia\System\System` and the 104 classes of
`packages/query` listed under [Utopia\Query](#utopiaquery-the-classifiers-the-tokenizers-query-the-ast-and-the-schemas) are registered unless
`utopia.libraries` leaves them out: they have no PHP implementation. Their signatures are in `stubs/`, `packages/image/stubs/`,
`packages/user-agent/stubs/`, `packages/domains/stubs/`, `packages/emails/stubs/`,
`packages/validators/stubs/`, `packages/auth/stubs/`, `packages/query/stubs/`, `packages/detector/stubs/`, `packages/compression/stubs/`, `packages/balancer/stubs/` and `packages/system/stubs/` for PHPStan.
CI's PHPStan and Rector use `utopia.libraries = "system"` because their bootstrap
(`app/init/constants.php`) calls `System::getEnv()`. They use stubs for the other native classes.

With the default configuration, Composer loads the optional Auth, Abuse and Query classes.
To select their native implementations, set the library names before PHP starts.

```sh
export _APP_EXTENSION_LIBRARIES=abuse-result,auth,query-types
```

The optional switch `abuse-result` registers `Utopia\Abuse\Result`.
Fixed and sliding windows pass their counts to it and token buckets pass their available balance.
The independent `abuse-identity` switch registers `Utopia\Abuse\Challenge\Identity` for IP prefixes and User-Agent hashes.
PHP retains the clocks, keys and storage adapters.

The stable libraries stay enabled. Some stable classes still ship in PHP.
`Id`, `Role`, `Permission` and
`DateTime` of `utopia-php/database`, and its `Key`, `Label` and `UID` validators, are registered by
default and their PHP stays in `vendor/`. See
[Utopia\Database](#utopiadatabase-id-role-permission-and-datetime) and
[Utopia\Database\Validator](#utopiadatabasevalidator-key-label-and-uid). So is
`Utopia\Http\Router`, whose PHP stays in `packages/http`: see
[Utopia\Http\Router](#utopiahttprouter).

PHP reads the selection once at module startup. Restart PHP after changing it.
Each library is canaried on Cloud before it becomes the default.

Each binding module describes its library with a `Library` (`src/libraries.rs`): its package's
name, whether it is switchable, the libraries it needs, and its hooks into the module's lifecycle.
`LIBRARIES` lists them, each after the libraries it needs, and `php --ri utopia` prints every one
with its kind and whether the process registers it:

```text
Library => Kind => Registered
dsn => stable => yes
```

CI runs `crates/extension/tests/run.sh` in the development image. It reads the switchable libraries
from `php --ri utopia`. For `query-types`, PHPUnit runs the query package with the switch on.
`QueryTypesIntegrationTest` starts a separate PHP process with the opposite selection and compares both
implementations. The extension job fails on skips and excludes the other query E2E tests, which
require database servers. Run the full package with the services in `packages/query/docker-compose.yml`
before enabling the library. The extension test runner runs the full Auth PHPUnit suite with the
Auth switch off and on. Both runs fail on skipped tests or an empty suite.
For `abuse-result`, `abuse-identity` and `abuse-challenge-types`, `packages/abuse/tests/E2E/AbuseParityTest.php` compares the two selections in PHPUnit.
The full abuse suite also needs MySQL, Redis, a Redis cluster and a disposable Appwrite project.
Older switchable libraries use `tests/<name>.php` alongside their package tests.

`tests/libraries.php` then checks `utopia.libraries`: with it unset, the extension must register
exactly the classes listed in `tests/libraries.expected` (a class added to a default library adds
a line there); with it set, only those of the libraries named.

`tests/opcache.php` then declares a PHP subclass of every class the extension registers and runs
with opcache on, with no switch and with all of them: opcache copies a cached subclass, with the
defaults and constants it inherits, into shared memory and frees what it copied from as PHP's
allocator's memory. A default or constant built outside that allocator (an initialized empty array
rather than `engine::empty_array()`) corrupts the heap there, and the script crashes.

Once a library has run on the extension everywhere, its PHP class is removed and the class is
registered unconditionally. Its corpus goes with it, since there is nothing left to compare
against; the package's own tests keep running on the extension. The package stays published at its
last release for projects outside this repository; the root `composer.json` keeps `replace`-ing a
package removed whole so it is never installed here.

## Utopia\Detector

Over `crates/utopia/detector`, always registered: every class of `packages/detector` (the
`Detector` and `Detection` bases, the `Framework`, `Packager`, `Rendering` and `Runtime` detectors,
`Strategy`, and the 15 frameworks, 3 packagers, 2 renderings and 11 runtimes). The PHP sources were
removed once it ran in every Cloud region (2026-11-23); their signatures are in
`packages/detector/stubs/`, one file per class, for PHPStan and editors.

Built by hand like the validators (`src/classes/`), in `src/detector/`: the same names, inheritance
chain, constants, signatures and typed properties (`$options`, `$inputs`, `$packager`, `$framework`,
`$strategy`, `$fallbackFile`, `Strategy`'s private `$value`), so `get_parent_class()` (which the
framework ranking counts), `instanceof`, `==`, `clone`, `serialize()` and `var_dump()` behave as in
PHP. Each leaf answers from the crate's struct of the same name. `detect()` follows the PHP method
step by step: a native option answers from the crate, any other (a PHP subclass, or a PHP class
extending a base) has its own `getName()`, `getFiles()`, `getPackages()`, `getLanguages()`,
`getFileExtensions()` and `setPackager()` called as PHP calls them, as many times and in the same
order; a subclass overriding `Framework::dependencies()` or `Strategy::getValue()` is called too.
The ranking (most matches, then fewest parents, then Astro yielding to the runner-up), the
`package.json` / `pubspec.yaml` parsing (`json_decode`, then `yaml_parse`, through `php-std`) and
the static fallback are the crate's, shared with the service slices. `Invalid strategy: x` and
`Invalid input type 'x'` are thrown as PHP's `\Exception` and `\InvalidArgumentException`, with the
argument's bytes.

What the leaves return (names, file and package lists, and each command for `yarn`, `npm`,
`pnpm` and any other packager) is built from the crate once, in MINIT, as interned strings and
persistent immutable arrays, and returned without an allocation, as PHP returns the literals
OPcache holds. `detect()` reads the inputs where they lie and asks a native option nothing
through PHP.

`packages/detector/tests` run on the extension. While both existed, `tests/detector.php` (5,536
lines) was identical on both; it went with the PHP classes, since there is nothing left to compare
against. It covered reflection of every class, every leaf's answers and commands with every packager,
adapters over 38 configurations, every pair of frameworks in both orders (675 cases), 3,000 seeded
random projects, 40 real-world projects through all four detectors, 42 manifests (valid, invalid,
deeply nested, YAML), rendering builds, runtime strategies, argument coercion and errors, PHP
subclasses of the bases, leaves and detectors, and a 5,000-file repository, and asserted the
differences below at its end. Nothing in Appwrite or Cloud subclasses a detector class.

Known differences from the PHP classes:

- The warnings and deprecations `yaml_parse()` raises for a manifest or `pubspec.yaml` that is not
  YAML are not raised. PHP silences them with `@`, so only an error handler that ignores
  `error_reporting()` saw them.
- A PHP option whose `getName()` answers differently from one call to the next is scored under
  each answer, as in PHP, without PHP's `Undefined array key` warning for a name it had not
  answered first.
- An overriding `dependencies()` or a PHP option's `getPackages()` is compared by its string
  values: PHP's `in_array(..., true)` also matched an integer package against an integer name.
- An exception names the caller's file and line, since the classes have no PHP source.

## Utopia\Compression

Over `crates/utopia/compression`, always registered: the abstract `Compression` and the seven
algorithms of `packages/compression` (`Brotli`, `Deflate`, `GZIP`, `LZ4`, `Snappy`, `XZ`, `Zstd`).
The PHP sources were removed once it ran in every Cloud region (2026-11-25); their signatures are
in `packages/compression/stubs/`, for PHPStan and editors.

Built by hand like the detector, in `src/compression.rs`: the same names, inheritance, constants,
signatures and typed properties (`Brotli`'s `$level` and `$mode`, `Deflate`'s private `$level`,
the promoted `$level` of `LZ4` and `Zstd`), so `instanceof` (which the HTTP response checks),
`clone`, `==`, `serialize()`, `var_dump()` and PHP subclasses behave as in PHP. A subclass's
`getName()` and `Brotli::getLevel()` are called as PHP calls them. `isSupported()` is abstract and
static on the base, which the engine only allows an internal class through a flag set after
registration.

The codecs are the C libraries PHP's extensions link, at the same versions: the system's zlib and
libzstd (the `libz.so.1` PHP loads and the `libzstd.so.1` ext-zstd loads, both already in
`php:8.5-cli-alpine`), and C brotli 1.2.1 (`brotlic-sys`) and LZ4 1.10.0 (`lz4-sys`) built from
source and linked statically; Snappy is the crate's port of snappy 1.2.1. Each is called with
the parameters, buffer sizes and calls of `gzencode()`, `gzdecode()`, `gzdeflate()`, `gzinflate()`,
`zstd_compress()`, `zstd_uncompress()`, `brotli_compress()`, `brotli_uncompress()`,
`lz4_compress()`, `lz4_uncompress()`, `snappy_compress()` and `snappy_uncompress()`, so the bytes
written are PHP's, byte for byte, and what PHP's function rejects (with which warning, returning
`""`) is rejected the same way. `XZ` calls `xzencode()` and `xzdecode()` as the PHP class does: it
works exactly when ext-xz is loaded, which `appwrite/base` does not.

Where it is faster: the input is read in place from the PHP string, and the output is written
straight into the PHP string returned (PHP's functions copy theirs once or twice, and grow it
step by step), so decompressing 64 MB holds the input and the output and nothing else. A gzip
trailer's length sizes the output at once. zlib's streams are kept per process and reset (zlib
defines a reset stream as a new one); zstd's contexts and brotli's coders are created and freed
per call, as PHP does, but zstd's and the brotli encoder's small blocks come from PHP's allocator
rather than `malloc()`. A kept zstd context changed which error a corrupt frame reports, so none is kept.

`packages/compression/tests` run on the extension, and so does `tests/compression.php` (5,702
lines), diffed against `tests/compression.expected.jsonl`: what it printed on the PHP classes
before they were removed (it was identical on both). It covers what every algorithm writes at every level (Brotli 0 to 11, LZ4 0 to 12, Zstd -5
to 22) for 15 inputs up to 3 MB, read back by the class and by PHP's own function; what PHP's
functions wrote (gzencode and gzdeflate at every level, zstd_compress at every level,
brotli_compress at every level and mode, lz4_compress, snappy_compress, and their incremental forms)
read by the classes; concatenated gzip members, gzip headers PHP never writes, trailing bytes,
skippable and legacy zstd frames (`tests/fixtures/compression`, written by zstd 0.4.7 to 0.7.5);
every algorithm's output truncated and corrupted at a dozen places; 65 MB both ways; levels,
constructors and argument coercion; `fromName()` and 1,342 `fromAcceptEncoding()` cases (61 headers
against 22 `$supported` lists); reflection of every class; PHP subclasses; and, in processes of
their own, frames claiming more than `memory_limit`. The differences below are asserted at its
end. What PECL `zstd`, `lz4` and `snappy` wrote, and what their decoders said of the classes' bytes,
is stored in `tests/fixtures/compression/pecl.json` (written by `pecl.php` there, on
`appwrite/base` 2.5, which has them), so the corpus runs without them; PECL `brotli` is called.
Nothing in Appwrite or Cloud subclasses a compression class.

Known differences from the PHP classes:

- A warning (`gzdecode(): data error`) or exception names the caller's file and line, since the
  classes have no PHP source.
- A closure cannot be bound to the scope of an internal class: `Closure::bind()` into one warns
  and returns `null`, where PHP's classes allowed it.
- When `memory_limit` runs out, both end the request with the same fatal error at the same point;
  the stack trace has no frame inside the package, and outside the frame and length claims the
  corpus checks, the size it says was asked for can differ by the few bytes the buffers differ by.
- The working memory of zstd's contexts and brotli's encoder comes from PHP's allocator in blocks
  under 2 MiB (each freed by the end of the call), so it counts against `memory_limit` while a call
  runs, where `malloc()` did not; near the limit, blocks come from `malloc()` again.

The classes need none of PECL `brotli`, `zstd`, `lz4` and `snappy`, and neither does the corpus but
for `brotli`, so `zstd`, `lz4` and `snappy` can leave `appwrite/base`; `brotli` stays while
`packages/http`'s `Response` streams with `brotli_compress_init()` (without it, a streamed
response falls back to gzip).

## Utopia\Balancer

Over `crates/utopia/balancer`, always registered: every class of `packages/balancer` (`Option`,
the abstract `Algorithm`, `First`, `Last`, `Random`, `RoundRobin`, `Balancer` and `Group`). The
PHP sources were removed once it ran in every Cloud region (2026-11-26); their signatures are in
`packages/balancer/stubs/`, for PHPStan and editors.

Built by hand like the detector, in `src/balancer.rs`: the same names, inheritance, signatures and
typed properties (`Option`'s private `$state`, `Balancer`'s `$algo`, `$filters` and `$options`,
`RoundRobin`'s `$index`, `Group`'s protected `$balancers`, `$runHistogram` and promoted `$name`), so
`instanceof`, `clone`, `==`, `serialize()`, `var_dump()` and PHP subclasses behave as in PHP;
`packages/cdn`'s `CdnOption` extends `Option`. An option's state holds any PHP value and gives it
back as it is: objects and closures by handle, references written through as PHP writes them
(typed ones checked), numeric keys stored as PHP stores them, and an uninitialized `$state` read,
written and unset as PHP's `??`, `[]=` and `unset()` treat it.

`run()` and `getFilteredOptions()` call the filters as `getFilteredOptions()` calls
`array_filter()`: each filter over the options the ones before it kept, as many times and in the
same order, resolved from `Balancer`'s scope (so `self::`, `static::` and private method callables
resolve as in PHP), on the options and filters the run started with. A native algorithm then
picks with the crate's `First`, `Last` or `RoundRobin`; `Random` draws from PHP's own engine
(`array_rand()`'s draw), so `mt_srand()` replays PHP's picks exactly. A PHP algorithm, a subclass's
override of `run()` or `getFilteredOptions()`, `Group`'s balancers and its telemetry adapter
(`createHistogram()` with the same arguments, `record()` with the duration and `['name' => ...]`)
are called as PHP calls them. The crate's filters ran option by option; they now run filter by
filter, as PHP's do. Its `Group` is not in this repository yet (it records to `utopia-telemetry`,
which is not either), so the extension's `Group` is its own.

Where it is faster: a run without filters on a native algorithm calls no PHP code, and picks
straight from the options list with nothing copied but the option returned; a run with filters
makes the same calls as `array_filter()` and builds one list where PHP built two. `Group` looks up
its telemetry classes and `createHistogram()` once per request.

`packages/balancer/tests` run on the extension (and `packages/cdn/tests` pass on it), and so does
`tests/balancer.php` (885 cases), diffed against `tests/balancer.expected.jsonl`: what it printed
on the PHP classes before they were removed (it was identical on both). It covers reflection of every class; 34 keys against
7 states for every `Option` method, argument coercion in weak and strict mode, references and
typed references in state, destructor order, uninitialized options; every algorithm over 14 kinds
of arrays (empty, keyed, sparse, holes, references, non-options), `Random` under 6 seeds and the
legacy engine, its distribution and its sharing of `mt_rand()`'s engine, `RoundRobin` from 9 start
indexes and at `PHP_INT_MAX`; 26 kinds of filters (closures, strings, arrays, invokables,
`__call()`, first-class callables, return values of every type, by-reference and typed
parameters) under three algorithms, invalid callables, filter order and count, filters that
throw, add options or filters mid-run, or change state; PHP algorithms and subclasses of the
algorithms, `Balancer` and `Group`; properties replaced through reflection; Appwrite's avatar
provider loop and Cloud's CDN purge filter; `Group`'s fallbacks and telemetry. The differences
below are asserted at its end. Nothing in Appwrite or Cloud subclasses a balancer class but
`packages/cdn`'s `CdnOption` (an `Option`).

Known differences from the PHP classes:

- A closure cannot be bound to the scope of an internal class: `Closure::bind()` into one warns
  and returns `null`, where PHP's classes allowed it.
- An internal class, or a PHP class extending one, cannot be made lazy:
  `ReflectionClass::newLazyGhost()` and `newLazyProxy()` throw for `Option`, `Balancer` and their
  subclasses.
- An exception thrown in a filter has no `array_filter()` or `getFilteredOptions()` frame in its
  trace, and an exception names the caller's file and line, since the classes have no PHP source.

## Utopia\Database: Id, Role, Permission and DateTime

Over `crates/utopia/database` (the modules without I/O: `id`, `role`, `permission`, `datetime` and
`error`), always registered: `Utopia\Database\Id`, `Role`, `Permission` and `DateTime` of
`utopia-php/database` 10.2 (in `vendor/`), so Composer never loads those four files. The rest of
the package, `PermissionType` and `Utopia\Database\Exception` included, stays PHP. The default
since it ran in every Cloud region (2026-11-25). Unlike the packages in `packages/`, the PHP classes
cannot be deleted here: they are utopia-php/database's, so `utopia.libraries` without `database`
still brings them back, and the corpus below still runs against them.

Built by hand like the balancer, in `src/database.rs`: the same names, signatures, static methods,
private promoted properties (`Role`'s `$role`, `$identifier` and `$dimension`, `Permission`'s
`$role` and `$permission`), `Permission`'s private static `$aggregates` and `DateTime`'s protected
static `$formatDb` and `$formatTz` and private constructor, so `==`, `clone`, `serialize()`,
`var_dump()`, reflection and PHP subclasses behave as in PHP. `Role::parse()`,
`Permission::parse()`, `Permission::aggregate()`, `Id::unique()` and `DateTime::setTimezone()`,
`formatTz()` and `nowAfter()` are the crate's; a string that is not UTF-8 is read byte for byte.
`aggregate()` takes `PermissionType` cases and throws the closure's `TypeError` for anything else,
as PHP does. A `Role` subclass's getters, and a `\DateTime` subclass's `format()` and `add()`, are
called as PHP calls them. Errors are PHP's: `\Exception` from `Role`, `Utopia\Database\Exception`
(made with its constructor, so `$state` is set) from `Permission` and `DateTime`, wrapping PHP's own
`DateMalformedStringException`.

Where it is faster: `Permission::read(Role::any())` and the other types return an interned string
for a role without identifier or dimension; a role object is read from its slots rather than
through three getter calls and two new objects; `DateTime::format()` reads the `\DateTime`'s fields
in place and writes the 23 bytes itself; `now()` formats the clock in UTC without a `\DateTime`.
The crate's dates are UTC only: with another default timezone (`date_default_timezone_set()`), or
`$formatDb` or `$formatTz` changed by a subclass, or for input the crate does not parse, the methods
make the same `\DateTime`, `\DateTimeZone` and `\DateInterval` calls the PHP class makes.
`addSeconds()` always does, to change the caller's `\DateTime` exactly as PHP's `add()` does.

The package's own `IdTest`, `RoleTest`, `PermissionTest` and `DateTimeTest` run on the extension,
and `tests/database.php` (6,779 cases) is identical on both (`run.sh`, "database (against
vendor/)"): reflection of every class; `Id::custom()`
and `Id::unique()` (length, hex, time order, uniqueness and spread of the padding, for 14 paddings
and 7 coercions); `Role::parse()` of 59 strings and every factory with 15 argument lists, `"0"`
identifiers and dimensions, bytes that are not UTF-8; `Permission::parse()` of 54 strings and of
3,000 seeded random ones, every type for 19 roles, `aggregate()` with `null`, `write` expansion,
`$allowed` subsets, duplicates, keys, invalid strings, non-string elements and wrong `$allowed`;
`var_dump()`, `serialize()`, `==`, `clone` and objects made without their constructor; PHP subclasses
of `Role`, `Permission` and `\DateTime`; `DateTime`'s methods over 40 strings, 13 dates, 14 second
counts in 3 timezones, three default timezones, and its formats changed. The differences below are
asserted at its end. Nothing in Appwrite or Cloud subclasses these classes.

Known differences from the PHP classes:

- An exception names the caller's file and line, and its trace has no frame inside the package,
  since the classes have no PHP source; a `TypeError` for an element of `aggregate()`'s
  `$permissions` does not say `called in .../Permission.php on line 184`.
- `Permission::$aggregates` is declared, but `aggregate()` expands `write` as it is declared, even
  if code bound to the class's scope changed it.
- `Id::unique()` waits for the microsecond to change as `uniqid()` does, but keeps its own last
  value: an `Id::unique()` and a direct `uniqid()` in the same microsecond can share their first 13
  characters (the padding still differs).
- A closure cannot be bound to the scope of an internal class: `Closure::bind()` into one warns
  and returns `null`, where PHP's classes allowed it.

## Utopia\Database\Validator: Key, Label and UID

Over `crates/utopia/database`'s `validator` module, always registered as `database-validators`:
the `Key`, `Label` and `UID` validators of utopia-php/database 10.2. The default since they ran in
every Cloud region (2026-11-29). They are kept apart from `database` so either can be rolled back
alone: the PHP classes are utopia-php/database's and cannot be deleted here, so `utopia.libraries`
without `database-validators` still brings them back from `vendor/`, and the corpus below still runs
against them. `database-validators` brings `validators`,
since the classes extend `Utopia\Validator\Validator`. Structure, the query validators and
`IndexDefinition` stay PHP: they read PHP `Document`, `Attribute`, `Profile` and `Query` objects and
call PHP validators, closures and subclasses throughout (appwrite-labs/cloud#7823).

Built by hand like the validators of `packages/validators`, in `src/database_validators.rs`: the same
names, signatures and parameter defaults (`Database::MAX_UID_DEFAULT_LENGTH`), and `Key`'s
`protected string $message` and its promoted `protected readonly bool $allowInternal` and
`int $maxLength`, read and written when PHP reads and writes them. Appwrite's `CustomId` (a `Key`) and
`KeywordId` (a `UID`), a subclass that sets the message or the readonly properties itself, objects
made without a constructor, a second `__construct()`, `var_dump()`, `serialize()`, `clone` and
reflection all behave as on the PHP classes.

The package's own `KeyTest`, `LabelTest`, `UIDTest`, `RolesTest` and `PermissionsTest` run on the
extension. `tests/database-validators.php` is identical on both (`run.sh`, "database-validators
(against vendor/)"). It covers reflection of the three classes; 17 validators over 120 strings, 13 values that
are not strings and 3,000 seeded random strings; constructor coercion and errors in weak and strict
mode, named arguments and extra arguments; uninitialized, unset and reflection-written properties;
seven PHP subclasses; and the package's `Permissions`, `Roles` and `Query\Cursor`, which build the
classes.

Known differences from the PHP classes:

- The methods have no `#[\Override]` attribute, and the class has no file.
- A closure cannot be bound to the scope of these classes (it can be bound to a subclass's).

## Utopia\System\System

Over `crates/utopia/system`, always registered. The PHP source was removed once it ran in every
Cloud region (2026-12-01); its signatures are in `packages/system/stubs/`, for PHPStan and editors.
Edge and DNS leave `system` out of `utopia.libraries` and keep the PHP class of the utopia-php/system
release they lock (0.10.x); 0.11.x is the last release with it. Built by hand in `src/system.rs`: every
public static method with `System.php`'s name, parameters, defaults and return type, the public
constants (`X86`, `PPC`, `ARM64`, `ARMV7`, `ARMV8`) and the private ones (reflection lists them),
and the same exceptions (`Exception`, `DivisionByZeroError`, `TypeError`) with the same messages. The
package has no other class.

- `getEnv()`, which Appwrite and Cloud call about 790 times, reads the variable as PHP's `getenv()`
  does: the SAPI's own variable first (none under the CLI and Swoole), then the C library's
  `getenv()` on the name's bytes as they are, so `putenv()` in the same process shows at once. An
  empty or `"0"` value gives `$default`, which comes back as it was passed. Nothing is allocated but
  the string returned.
- `getCPUUsage()`, `getIOUsage()` and `getNetworkUsage()` wait between their two samples by calling
  PHP's own `sleep($duration)`, as `System.php` does. Under Swoole's runtime hooks the wait is a
  coroutine yield, as it is for the PHP class, and a negative duration is `sleep()`'s `ValueError`.
  The crate is built without its `async` feature, so the extension has no Tokio: its measurements
  complete on their first poll, since PHP has already waited.
- Reads of `/proc` and `/sys` warn as `file_get_contents()` does where `System.php` does not silence
  them with `@`; `getDiskTotal()` and `getDiskFree()` call PHP's `disk_total_space()` and
  `disk_free_space()`, with their warnings and errors. Their default directory is the package's
  `src/`, where `__DIR__` points in `System.php`, found through the Composer autoloader (the current
  directory when no Composer autoloader knows the class).

`packages/system/tests` run on the extension, and so does `tests/system.php`, diffed against
`tests/system.expected.jsonl`: what it printed on the PHP class before it was removed (it was
identical on both, on the same host). It covers reflection of the class, its constants and methods;
every method, exactly where the answer does not depend on the machine (OS and, on x86_64,
architecture and the `is*()` checks), against what PHP's own functions read where it does (hostname,
CPU count, total memory and disk, `PATH` and `HOME`), and by type, keys and range otherwise (the CPU
limit and memory, free memory and disk, CPU, IO and network usage); `getEnv()` over set, empty, `"0"`, unset and
binary variables, `putenv()` between calls, every kind of default, coercion and errors in weak and
strict mode, named and extra arguments; the error cases; and, under Swoole, the waits yielding to
other coroutines.

Known differences from the PHP class:

- `getMemory()`'s cgroup cases (the package's `CgroupMemoryTest`, which replaced `php_uname()`,
  `is_readable()` and `file_get_contents()` with functions of the `Utopia\System` namespace that only
  PHP code calls) are the crate's `memory_follows_the_cgroup_limit` test.
- The private helper methods (`getProcStatData()`, `countCpuList()`, ...) are not registered.
- `getDiskTotal()`'s and `getDiskFree()`'s `$directory` is optional with no default value in
  reflection: an internal method's default is PHP source evaluated with no file, where `__DIR__`
  crashes. Called without it, they use the package's directory as PHP does.
- An exception names the caller's file and line, and its trace has no frame inside the class; the
  class has no file.
- Files are read without consulting `open_basedir`.

## Utopia\Http\Router

Over `crates/utopia/http`'s `Router` (the crate without its `server` feature: the routing table
alone, no hyper or Tokio), always registered: Composer never loads `packages/http/src/Router.php`.
`Router::match()` runs on every API request. The default since it ran in every Cloud region
(2026-12-01). Unlike the other packages here, `packages/http` keeps its PHP `Router`: the
`utopia-php/http` mirror is the HTTP framework of services that do not load the extension (the
Open Runtimes executor, geo, pwned), so it does not require `ext-utopia`. `utopia.libraries`
without `http-router` brings `Router.php` back, and the corpus below still runs against it. A
service that loads the extension with an older `utopia-php/http` in `vendor/` should leave
`http-router` out of `utopia.libraries`: the class works with this repository's `Route` and
`RouteMatch`.

Built by hand in `src/http_router.rs`: every public static method with `Router.php`'s name,
parameters, return type and exceptions (`\Exception` with the same messages, and the
`TypeError`s and `ArgumentCountError`s of a userland method), the typed constants
`PLACEHOLDER_TOKEN` and `WILDCARD_TOKEN`, and the four protected static properties with their types
and defaults.

- **The crate matches, PHP keeps the routes.** The crate stores each method's templates and the
  param positions, and finds the template a path lands on: static segments preferred over params,
  then the method's `*` and `prefix/*` templates, then the wildcard route. The `Route` objects stay
  in `Router::$routes`, the array PHP keeps for the class, so `getRoutes()` returns the array
  `Router.php` would, copy on write included, and PHP frees it when the request ends.
- **The Route's own methods are called as `Router.php` calls them:** `getPath()`, `getMethods()` and
  `setPathParam()` when a route or alias is added, after the checks and before it is stored, so one
  that throws leaves nothing registered (the param names as `Router.php`'s array keys them, integers
  for decimal names), and `$route->resolveParams($path, $template)` for the params
  of a match, which comes back as `new RouteMatch($route, $params)`. A subclass's overrides run.
- **Bytes:** paths and methods reach the crate one char per byte, so templates compare as PHP
  compares them whatever the encoding (invalid UTF-8 and NUL bytes included), and messages carry
  PHP's bytes.
- **Per process:** the table is in the process's memory, built when the routes are registered.
  Swoole forks its workers after Appwrite and Cloud register their routes, and each worker goes on
  with its own copy, as with `Router.php`'s static arrays. It is cleared when the request ends,
  with the static properties. Nothing blocks or yields, and a call into the router from a route's
  own method (`resolveParams()` calling `match()`) works.

`packages/http/tests`' `RouterTest`, `RouteTest` and `HttpTest` run on the extension.
`tests/http-router.php` is identical on both (`run.sh`, "http-router (against PHP)"): reflection of the
class, its constants, methods and static properties; argument coercion and errors (missing, extra and
named arguments, callables); a generated table (placeholder precedence, overlapping templates, root,
prefix and param wildcards, aliases on added and unadded routes, overrides on and off, every refused
registration and its message, unicode, percent-encoded, invalid UTF-8 and NUL paths, `0` segments,
numeric templates, repeated and empty param names, 100-segment and 13-position paths) matched with 12
methods over 102 paths; the wildcard route; `preparePath()`; `getRoutes()` copies; Route subclasses
that log, throw from and re-enter the router; `reset()`; and Appwrite's route table
(`tests/fixtures/http-router/appwrite.json`, recorded call by call by
`tests/fixtures/http-router/record.php`: 853 routes, 74 aliases, 929 templates) replayed and matched
with 28,784 requests (every path with generated params, with a trailing or leading slash, a query
string, an extra or a missing segment, upper case, with its methods, `HEAD` and `OPTIONS`).
`HTTP_ROUTER_TABLES` adds other recorded tables, such as Cloud's.

`bench/http-router.php` (release build, OPcache on, Appwrite's table): `match()` takes 0.16 to 0.39
of PHP's time, the more params a path's segments could be the less (a document path 11.0 µs → 1.9
µs); `preparePath()` 0.49. A method with no routes (`OPTIONS`, matched to the wildcard route,
~110 ns) and `getRoutes()` (~23 ns) cost a few nanoseconds more, the guard every handler that calls
PHP code runs under; `addRoute()` costs 1.2× PHP's (~1.0 µs a call, ~0.2 ms more for Appwrite's
928 calls, once per process), calling the Route's methods from Rust and keeping the crate's index
next to PHP's array.

Known differences from the PHP class:

- `Router.php` calls `$route->getPath()` once more for each additional method of a route; the
  extension calls it once.
- The protected `combinations()` generator is not registered (only `match()` calls it), and the
  static properties are written as `Router.php` writes them but only `$routes` and `$wildcard` are
  read back: a subclass that changes `$params` or `$allowOverride` itself is not followed.
- Params may sit at no more than 63 distinct segment positions across all routes (`Router.php` has
  no limit, but a path that deep would make it try 2^64 templates); a route past it is refused with
  an `\Exception` and changes nothing.
- An exception names the caller's file and line, and its trace has no frame inside the class; the
  class has no file.

## Utopia\Emails\Validator: Email, EmailCorporate, EmailDomain, EmailLocal and EmailNotDisposable

Over `crates/utopia/emails`' validators (its `service` feature), always registered. The PHP
sources (`packages/emails/src/Validator`) were removed once it ran in every Cloud region
(2026-12-01, appwrite-labs/cloud#8128); their signatures are in `packages/emails/stubs/Validator/`,
for PHPStan and editors. They stay a library of their own, `emails-validators`, apart from `emails`,
so `utopia.libraries` can leave them out; it brings `validators`, since the classes extend
`Utopia\Validator\Validator`. `Email` is the one Appwrite uses: account creation, email updates,
recovery, email and magic-URL tokens, users, messaging providers and the `email` attribute format.

Built by hand like the validators of `packages/validators`, in `src/emails_validators.rs`: the same
names, method order, signatures and descriptions, `getType()` `string` and `isArray()` `false`, and
`Email`'s `protected bool $allowEmpty` (declared in the class body, assigned by
`__construct(bool $allowEmpty = false)`), read for every string as PHP reads it. A subclass,
an object made without the constructor (the same uninitialized-property `Error`), a second
`__construct()`, `var_dump()`, `serialize()`, `clone` and reflection behave as on the PHP classes.
The PHP classes parse the value with `new Utopia\Emails\Email()`, whose `Utopia\Domains\Domain`
answers `isKnown()`, `isTest()` and `getRegisterable()`; both are the extension's, over the same
crates, so the classes here call the crate's `Address` directly and build no PHP objects.

`packages/emails/tests/Validator` runs on the extension, and so does `tests/emails-validators.php`,
diffed against `tests/emails-validators.expected.jsonl`: what it printed on the PHP classes before
they were removed (it was identical on both). It covers reflection of the five classes; eight
validators over 528 strings (local parts with every special character, quoted, commented, unicode
and 64/65 characters long; free, disposable, corporate, test, unknown, IDN and punycode domains, IP
literals, URLs and 253/254-character domains; leading, trailing and inner whitespace, NUL, control
characters, no-break spaces and invalid UTF-8; 10,000-byte inputs), 15 values that are not strings,
every byte in seven positions of an address and 20,000 seeded random strings; the constructor's
coercion and errors in weak and strict mode, named and extra arguments; uninitialized, unset,
by-reference and reflection-written properties; and eight PHP subclasses.

Known differences from the PHP classes:

- The classes have no file, and a closure cannot be bound to their scope (it can be bound to a
  subclass's).
- `Email`'s `ctype_print()` check is the C locale's: PHP's would follow a `setlocale(LC_CTYPE, ...)`
  call, which Appwrite never makes.

## Utopia\DSN\DSN

Over `crates/utopia/dsn`, always registered. Its PHP package, `packages/dsn`, was removed once the
extension had served it in every Cloud region (appwrite-labs/cloud#7503); `utopia-php/dsn` stays
published at 1.0.0 for other projects. It declares the PHP class's protected properties, so `==`,
`var_dump()` and `(array)` see what they saw in PHP. The DSN, `from()`'s user and its password are
`#[\SensitiveParameter]`, as in PHP, so exception traces never hold them.

Known differences from the PHP class it replaced:

- A DSN that is not UTF-8 is refused as malformed, where `parse_url` took any bytes.
- `from()` takes string parameters; PHP also round-tripped a list value (`['a' => ['b', 'c']]`).
- `serialize()` refuses the object, as it does every class with Rust state.
- PHP filled the protected `$params` with the parsed query on the first `getParam()`, which then
  showed in `var_dump()` and `==`; it stays `null` here.
- A user, password or path that URL-decodes to bytes that are not UTF-8 (`%FF`) reads exactly
  through its getter and lossily through `var_dump()`.

Its protected properties are getter-backed: they are computed from the parsed DSN only when PHP
reads them, so construction stores each component once, in `utopia-dsn`'s single buffer.

## Utopia\Geo\Database

Over `crates/utopia/geo`, always registered. It has no package and never had a PHP class: it
replaces the `appwrite-geo` service, which answered the same two fields over HTTP. Its signatures
are in `stubs/Geo.php`.

```php
Utopia\Geo\Database::lookup('8.8.8.8');   // ['countryCode' => 'US', 'continentCode' => 'NA']
Utopia\Geo\Database::lookup('10.0.0.1');  // null: no country is known for the address
Utopia\Geo\Database::edition();           // '2026-12'
```

The database is DB-IP's IP to Country Lite (CC BY 4.0, `Database::attribution()`), embedded in
the crate and so in `utopia.so`, which it makes about 5 MB larger. It sits in the library's
read-only pages: every PHP process that loads the extension shares one copy, a lookup is a binary
search with no I/O, and nothing is cached. A string that is not an IP address is `null`, whatever
its bytes. `crates/utopia/geo/README.md` says how to update the data.

## Utopia\Locale\Locale

Over `crates/utopia/locale`, always registered. Its PHP package, `packages/locale`, was removed once
the extension had served it in every Cloud region (appwrite-labs/cloud#7503); `utopia-php/locale`
stays published at its last release for other projects. The registered languages are the PHP
class's static state, so they live once per process and are cleared when the request ends, as
PHP clears static properties. `Locale::$exceptions` is still a PHP static property:
`Locale::$exceptions = false` works unchanged, and every call reads it. Translation files are read
through PHP's `file_exists()` and `file_get_contents()`, so Swoole's hooks, stream wrappers and
PHP's warnings apply. A file is read when it is registered, as in PHP, but a JSON object of strings
(every Appwrite translation file) is kept as its text and decoded on the language's first lookup,
once per distinct file: Appwrite registers 131 codes at boot and a process reads a few, so this
keeps about 4.5 MB per process out of memory. Anything else is decoded at registration, so its
errors are raised at the same point as before. `getTranslations()` builds a language's array once and returns it by
refcount afterwards, as PHP returns `self::$language[$name]`. The class is built by hand like the
validators (`src/classes/`): `$default` and `$fallback` are real public properties, and its methods
skip ext-php-rs's per-call argument parsing and `zend_try`, which made `#[php_class]` slower than
PHP's class.

Known differences from the PHP class it replaced:

- `setLanguageFromArray()` refuses a translation that is not a string; PHP stored it and returned it.
- A language name, translation key or text that is not UTF-8 is refused with an `Exception` when it
  is registered, where PHP stores the bytes; translation files are always UTF-8 (`json_decode`
  refuses anything else). A key or name looked up with such bytes is read with U+FFFD in their
  place, so it can only match one that holds U+FFFD itself; the `{{key}}` returned for a missing key
  keeps the exact bytes.
- Reading an unregistered default language raises the same `TypeError` without PHP's
  `Undefined array key` warning before it.
- `serialize()` refuses the object, as it did when the class held Rust state.

A warning PHP raises inside the class (`file_get_contents()` of a missing file) names the caller's
file and line, since the class has no PHP source.

## Utopia\UserAgent\UserAgent

Over `crates/utopia/user-agent`, always registered. Once the extension had served it in every Cloud
region (appwrite-labs/cloud#7503), the PHP parser (`UserAgent.php` and `Detection\*`) was removed
from `packages/user-agent`, which now requires `ext-utopia` like `packages/image`; 0.1.x on
Packagist is the last release that parses in PHP. What `UserAgent` returns are the package's own
`OperatingSystem`, `Client`, `Device` and `Bot` objects, built by their PHP constructors once per
agent and returned as the same object on every call, as in PHP. The class is built by hand, like
`Locale`: it is final with a private constructor, and its state is the PHP class's own private
typed properties (the promoted `readonly string $value` last), so `==`, `var_dump()`, `(array)`,
`isset()`, `clone` and `serialize()` behave as in PHP, and arguments are coerced and refused with
PHP's own `TypeError` and `ArgumentCountError` messages.

`packages/user-agent/tests` run on the extension. Known differences from the PHP class it replaced:

- A closure bound to the class's scope (`Closure::bind($fn, $agent, UserAgent::class)`) cannot
  read or write its private properties: PHP refuses to bind to an internal class's scope, with a
  deprecation warning.

## Utopia\Domains\Domain

Over `crates/utopia/domains`, always registered: the Public Suffix List parser of `packages/domains`.
Once the extension had served it in every Cloud region (appwrite-labs/cloud#7503), the PHP class
(`src/Domain.php`) was removed from `packages/domains`, which now requires `ext-utopia` like
`packages/image`; 4.4.x on Packagist is the last release that parses in PHP. The registrars make
network calls, so they and the validators stay PHP. The crate embeds the list directly from
`crates/utopia/domains/data/public-suffix-list.txt` (refreshed by `packages/domains/data/import.php`).
PHP fills the class's protected properties as
its getters run (`getTLD()` sets `$TLD`, a matching `getSuffix()` sets `$suffix` and `$rule`), and the
binding shows the same properties, so `==`, `var_dump()` and `(array)` see what they see in PHP.

`packages/domains/tests` run on the extension. Known differences from the PHP class it replaced:

- The exception for a URL (`http://`, `https://`) holding bytes that are not UTF-8 shows them as
  U+FFFD; PHP's message keeps the bytes. One holding a NUL byte is thrown with it, as PHP does.

A PHP subclass, with properties of its own, clones as in PHP (fixed in ext-php-rs 0.16.5,
extphprs/ext-php-rs#838).

## Utopia\Emails\Email

Over `crates/utopia/emails`, always registered: parsing, the local-part and `FILTER_VALIDATE_EMAIL`
checks, the free and disposable lists and the canonical forms of `packages/emails`. Once the
extension had served it in every Cloud region (appwrite-labs/cloud#7503), the PHP class
(`src/Email.php`) was removed from `packages/emails`, which now requires `ext-utopia` like
`packages/image`; 0.8.x on Packagist is the last release that parses in PHP. The `Canonicals`
provider classes stay PHP. The validators are the extension's too (see
[Utopia\Emails\Validator](#utopiaemailsvalidator-email-emailcorporate-emaildomain-emaillocal-and-emailnotdisposable)).
The crate embeds the lists directly from `crates/utopia/emails/data/{free,disposable}-domains.txt`,
which `packages/emails/import.php` refreshes.

What `Email` asks of its domain is `Utopia\Domains\Domain`'s: the binding makes the
`$domainInstance` object with `new Domain()` and calls `isKnown()`, `isTest()`, `getRegisterable()`
and `getSub()` on it as PHP does, so it is whichever implementation `domains` selects, throws the
same exception for a URL, and fills the same properties. `==`, `var_dump()`, `(array)` and `clone`
(which shares `$domainInstance`) see what they see in PHP.

`packages/emails/tests` run on the extension. Known differences from the PHP class it replaced:

- The protected helpers `initializeProviders()`, `getProviderForDomain()` and `isDomainSupported()`
  and the protected static properties `$freeDomains`, `$disposableDomains` and `$providers` do not
  exist: a subclass cannot call or read them. Nothing in Appwrite or Cloud subclasses `Email`.

## Utopia\Query: the classifiers, the tokenizers, Query, the AST and the schemas

Over `crates/utopia/query`, always registered. The PHP sources of the classes it serves were
removed once it ran in every Cloud region (2026-11-24); their signatures are in
`packages/query/stubs/`, one file per class, for PHPStan and editors. `packages/query` was about
300 classes and 104 of them are the extension's: the statement classifiers a database proxy
routes with: the `Classifier` interface,
`Classifier\SQL` (abstract), `Classifier\MySQL`, `Classifier\PostgreSQL`, `Classifier\MongoDB` and
the `Type` enum they return; the tokenizers; `Query`; the AST's parser and serializers; and the
schemas and the builders, each below. With the switch off, every other class of the package (`Method` and the other
enums, the schema's blueprints, the AST's nodes and walker, the hooks and exceptions) is still its
PHP source and works with these unchanged.

The sections below describe how each part was checked against the PHP class while both existed.
The two corpora (`tests/query.php` and `tests/query-builders.php`) went with the PHP classes,
since there is nothing left to compare against. The package's own tests and
`tests/query-coroutines.php` run on the extension in `tests/run.sh`.

The interface and the enum are registered too, not left in PHP: a class registered when the module
starts cannot implement a userland interface, and returning the extension's own enum case costs no
lookup. PHP code that implements `Classifier`, extends `Classifier\SQL` with its own `classify()`,
or extends a concrete classifier and calls `parent::classify()` works as before.

`crates/extension/tests/query.php` printed a corpus of results that had to be identical on both
implementations: every keyword the classifiers know, in three spellings and seven positions; SQL
with comments, quoted and dollar-quoted text, `COPY` and CTEs, bytes that are not UTF-8 and inputs
of 100 KB; seeded mutations of all of them; MySQL and PostgreSQL packets of every command and
message type around those statements; MongoDB `OP_MSG` messages for every command name with and
without `startTransaction`, with every BSON value type before it, truncated and with a byte
changed; 3,000 random messages; the enum's cases, `from()` and `tryFrom()`; `instanceof`,
reflection, `==` and `clone`; PHP classes that implement the interface or extend a classifier; and
the scalar arguments PHP converts. `packages/query/tests` run on the extension too, without
`tests/E2E`, which needs database servers. The corpus asserts one known difference:

- `ReflectionClass::isFinal()` is `false` for `Type`; a PHP enum reports `true`. Extending it is
  refused either way.

### The tokenizers

`Tokenizer\Tokenizer` and its dialects `MySQL`, `MariaDB`, `PostgreSQL`, `SQLite` and `ClickHouse`,
which the AST parser and the builders' statement checks call. `Token` and `TokenType` follow `query-types`. A
token is a value object, so `tokenize()` returns the package's own `Token`s, made by its constructor
with the cases of its enum, and `filter()` returns the objects it was given. An unterminated string
or identifier throws the package's `ValidationException`.

The corpus adds, on all six dialects: every statement of the classifier corpus; numbers,
placeholders, operators (PostgreSQL's multi-character ones, and near misses of them), strings and
identifiers with every escape, comments in all three forms and `#` inside each kind of quote; seeded
mutations of all of them; `filter()` of tokens it made, of tokens made by hand, of a keyed array and
of nothing; the class hierarchy; subclasses that read the quote character or change `tokenize()`;
and the scalar arguments PHP converts. It asserts two known differences:

- A tokenizer holds nothing. PHP keeps the SQL it last read, its length and its position in
  private properties, so a PHP tokenizer that has tokenized is not `==` a new one.
- `getIdentifierQuoteChar()` exists and returns the dialect's quote, but `tokenize()` does not ask
  it: a subclass that overrides it does not change the quote. Nothing in Appwrite or Cloud does.

Five tests in `packages/query/tests/Tokenizer/MySQLTest.php` reached the private
`replaceHashComments()` by reflection. They now read the rewritten SQL back from `tokenize()`,
whose tokens cover every byte, so they run on both implementations.

### Query

`Utopia\Query\Query`, the value object every query is. The extension registers its methods and
state as `Utopia\Query\NativeQuery`, and the package declares `Query` over it in `src/Query.php`.
That one PHP class holds the two constants that are arrays,
`LOGICAL_TYPES` and `GROUP_BY_TIME_BUCKET_INTERVALS`, which a class registered when the module
starts cannot. `Utopia\Database\Query` reads the first.

A query's values are PHP values (any value, nested queries among them), so the binding keeps them
as PHP holds them and uses the crate only for what a method is (`utopia_query::Method`): a nested
query stays the same object, `getValues()` returns the array that was stored, and changing a nested
query through it changes the one the parent holds. `clone` copies nested queries. `Method`,
`NullsPosition` and `CursorDirection` follow `query-types`. `ParsedQuery` and the exception
hierarchy use the same switch. `json_decode()` is PHP's own, called from the binding, so
`parse()` accepts and refuses exactly what it did. `toString()` writes the JSON itself when the
query holds only nulls, booleans, integers, UTF-8 strings and queries like it, which takes half of
PHP's time. Anything else (a float, an array, an object, a string that is not UTF-8, a subclass with
its own `toArray()`) goes to PHP's `json_encode()` as before. `contains()` raises the deprecation
`#[\Deprecated]` raised.

A query holds its attribute and alias as PHP strings and its method's case object, as PHP's
properties hold them: the constructor keeps the strings and the array it is given by refcount, the
getters return them without copying, and `clone` shares the values of a query that holds no
queries, as PHP's copy-on-write array does. `__construct()`, `getMethod()`, `getAttribute()`,
`getValues()`, `getAlias()` and the classifiers' `classify()` have hand-written handlers
(`src/classes/retarget.rs`), which skip ext-php-rs's per-call `setjmp` and argument parsing. Each
takes the calls PHP code makes (the types the method declares, the right number of arguments) and
hands any other to ext-php-rs's own handler, which converts and throws as before;
`tests/query-handlers.php` pins what they return and throw.

Subclasses are what most of the binding is about. `Utopia\Database\Query`, `Utopia\Audit\Query`
and `Utopia\Usage\UsageQuery` extend `Query`:

- `new static` makes an object of the class a method was called on, directly when the class keeps
  the extension's constructor and through its own when it has one, including through `parent::`.
- Where `Query.php` calls a method through `static` (`parseQuery()` from `parse()` and for nested
  queries, `isMethod()`, `on()`, `parse()` from `parseQueries()` and `fingerprint()`, `lessThan()`,
  `greaterThan()` and `between()` from the date helpers, `limit()` and `offset()` from `page()`,
  `validate()` for nested queries), a subclass's own runs, in the same order.
  `Utopia\Database\Query::parseQuery()`, which decodes children given as JSON strings, depends on it.
- Where `Query.php` calls `toArray()` or `shape()` on a query object (`toString()`, nested queries in
  `toArray()`, `diff()`, `fingerprint()`), a subclass's own runs. `Utopia\Database\Query::toArray()`,
  which writes a cursor document as its id, depends on it.
- An override must be compatible with the method it overrides, and PHP checks that against what the
  extension declares. Each array parameter is declared `array`. The cursor factories take
  `array|object` and are declared `array`, the nearest type an extension method can declare that an
  `array|object` override is compatible with; they accept an object all the same.
- The seven protected properties are declared and getter-backed, so a subclass reads
  `$this->method` and `var_dump()`, `==` and `(array)` see what they see in PHP.
- `serialize()` writes what PHP's class writes, a property at a time, and `unserialize()` reads it,
  so either reads what the other wrote. utopia-php/database hashes it for its cache keys. A subclass
  keeps the properties it declares.

The corpus adds: every method constructed on the class and on two subclasses, with and without
values, nested queries and an alias; every factory with arguments it takes and sixty seeded
argument lists from a pool of thirty values (strings, numbers, `NAN`, arrays, objects, enum cases,
queries); 470 JSON documents through `parse()`, `parseQuery()`, `parseQueries()` and
`fingerprint()` on the class and on subclasses, the 0.6 join layouts and malformed JSON among them;
setters, `getValue()`, `clone`, identity of nested queries; `groupByType()`, `getByType()`,
`getCursorQueries()`, `merge()`, `diff()`, `validate()` and `page()` over lists of every shape;
`compile()` through a recording compiler; named arguments; what `var_dump()`, `==`, `(array)` and
reflection show; a subclass that overrides every method reached through `static` and records the
order they ran in; and `Utopia\Database\Query` itself, with a `Document` as a cursor and children
given as JSON strings. It asserts these known differences:

- `Query` has a parent class, `NativeQuery`. In PHP it has none.
- More arguments than a method declares are an `ArgumentCountError`; PHP ignores the extras.
- A call that both omits an argument and passes a wrong one raises `ArgumentCountError`, a subclass
  of the `TypeError` PHP raises for it. The corpus compares the two as `TypeError`.
- `isset()` on a protected property from outside the class is `true`. Reading it is refused.
- A query that holds itself (`$query->setValues([$query])`) ends `toString()`, `toArray()`,
  `shape()`, `fingerprint()` and `validate()` with the engine's `Error` for infinite recursion. PHP
  builds arrays until memory runs out, which is fatal. `clone`, `groupByType()` and `getByType()`
  end with that `Error` on both. The extension asks the engine's own stack limit before each level,
  so the answer follows the stack it is on: the process's, a fiber's or a coroutine's.

One difference the corpus does not assert: `groupByType()`, `getByType()`, `getCursorQueries()`,
`merge()` and `validate()` read a listed query's method, attribute and values directly, where PHP
calls its `getMethod()`, `getAttribute()` and `getValues()`. A subclass that overrides those getters
is not consulted there. The three subclasses above do not override them.

One test in `packages/query/tests/API/HelperTest.php` read the `#[\Deprecated]` attribute of
`contains()` by reflection. It now asserts the deprecation the call raises, on both implementations.

### The AST's parser and serializers

`AST\Grammar`, `AST\Parser`, and `AST\Serializer` with its dialects `MySQL`, `MariaDB`,
`PostgreSQL`, `SQLite` and `ClickHouse`. The builders are their only callers. With `query-types`,
the expression and visitor interfaces and 21 readonly AST classes register at startup. The remaining node
classes, `AST\Walker` and the visitors still load from PHP.

The parser returns the package's own node objects and the serializers read them. Both go through
the nodes' property slots, not their constructors and not their property tables. The constructors
only assign, and the two that check something (a function's name, a cast's type) check what the
parser has already checked. The first use in a request verifies that each node class declares the
properties the extension expects in the order it expects, and throws an `Error` naming the class
if the package and the extension are out of step.

PHP recurses on its own heap, so it parses and writes a tree as deep as its memory allows. Rust
recurses on the native stack, which a Swoole coroutine keeps at 2 MB. Reading one level of a tree
takes 3.1 KB of it in a release build. So the binding measures a tree first, and works on anything
deeper than 32 levels on a larger stack: one kept per thread (`src/classes/stack.rs`, 4 MB mapped
with a guard page, resident only as far as it is used), so a deep tree costs no fresh page faults
on each call, and a stack mapped for the call (`stacker`) for a tree deeper than that holds. Nothing
that runs there calls PHP code. With this, the extension takes every tree PHP takes: the corpus goes to 20,000
levels, and under a 512 KB or 128 KB fiber stack both implementations stop at the same input,
where PHP's own engine overflows freeing the objects.

The corpus adds: `Grammar` on names and types with every kind of whitespace and bytes that are not
UTF-8; 209 statements, valid and not, parsed from two tokenizers and written by all six
serializers, then parsed again from what was written; each of those statements cut short after
every token, with every token dropped and every pair swapped, for the parser's errors; token
arrays that are empty, keyed, gapped, unfiltered or hold other values, and tokens made by hand with
values a tokenizer never produces; every node made by hand with values a parser never produces,
every pair of 31 operators nested on either side, floats at four `precision` settings, wrong
values in every array a node holds, and subclasses of nodes; trees 20,000 levels deep and chains
8,000 terms long; subclasses of the parser and the serializers; and the PHP walker and visitors
over parsed statements. It asserts two known differences:

- `serialize()` writes the whole statement itself. PHP's calls `serializeExpression()` and
  `quoteIdentifier()` on `$this`, so a subclass that overrides either changes the statement. Here
  the overrides apply only when called directly. The package's dialects are the only subclasses in
  Appwrite and Cloud.
- A chain of more than 1,024 `NOT` or sign operators is refused with the package's
  `ValidationException` (`Expression nesting too deep`). PHP parses it until its memory runs out.
  A tree deeper than 100,000 levels is refused the same way, past the depth PHP itself survives.

This PR also changes the PHP serializer, for both implementations. `crates/utopia/query` was
ported from a `Serializer.php` that keeps the parentheses of an equal-precedence right operand,
and the one on `main` drops them for every operator but `-`, `/` and `%`. So `a = (b = c)` was
written as `a = b = c`, which reads back as `(a = b) = c`. `packages/query/src/AST/Serializer.php`
is now the fixed version, with two tests in `tests/AST/SerializerTest.php` that fail on the old
one.

### Query types

The optional `query-types` library registers the five hook interfaces, `AST\Visitor`, `AST\Expression` and 43 readonly classes
with promoted properties. Function names, cast types and check constraint names are validated after assignment. These include the token, AST nodes,
builder arguments, parsed queries and schema column renames. Each class keeps standard
Zend property slots, so the parser and builders can use either implementation.
It registers `Exception`, `ValidationException` and `UnsupportedException`. The query crate
converts string codes before Zend initializes the message, code and previous throwable.
It also registers all 28 remaining enums, including Method,
TokenType, Placement, StringLiteral, and the builder and schema enums.
The crate supplies the case names, backing values and methods. Zend supplies enum
lookup and serialization. The PHP sources stay available when the switch is off.
The PHPUnit E2E test compares declaration order, values, lookup identity, serialization
and each public method's result. The ClickHouse formatter reads generators in order,
including rows with repeated keys. It writes scalar JSON rows directly and uses PHP's
encoder for nested data, floats, callbacks and invalid UTF-8. TabSeparated escapes
the original bytes. The switch leaves the existing stable query library enabled.

### String literals

`Utopia\Query\StringLiteral` is a PHP enum. The `query-types` switch registers the enum through Rust. The tokenizers, the parser, the
serializers and the schemas each take a case of it (or their dialect's default), and the crate has
the same four rules as `utopia_query::StringLiteral`: `quote()` for what the serializers and the
DDL write, `unquote()` for what the parser reads. A backslash escapes or not, PostgreSQL's
`E'...'` is its own token, a NUL or a backslash after a byte of 0x80 or above is refused where
the dialect refuses it, and `LIKE` keeps its `ESCAPE` clause through `Binary::$escape`.

The parser reads escapes in bytes, as PHP does. The extension hands it text with a character
for each byte, so it asks the crate's parser for `widened()` text: `E'\u00e9'` is then the two
bytes of `é`, each its own character, and comes back out as those two bytes.

The corpus runs 1,903 cases of this on both: 29 literals through six tokenizers and the parser
under each of the four rules, 18 strings through six serializers under each rule and through the
DDL of five dialects, `LIKE ... ESCAPE` read and written, and statements with input after them.
One known difference: the rules given to a tokenizer, a serializer or a schema are a protected
property `$literal` in PHP, which a subclass can read. The extension keeps them in Rust.

The crate's builders do not have these rules yet. They are not in the extension, so nothing
here reaches them, and they are to be brought level when the builders move.

### The schemas

`Schema` and `Schema\SQL` (both abstract), the dialects `Schema\MySQL`, `PostgreSQL`, `SQLite`,
`ClickHouse` and `MongoDB`, and the 16 `Schema\Feature\*` interfaces they implement. The
blueprints stay PHP: `Table`, `Column`, `ForeignKey`, `Index`, `CheckConstraint`, `RenameColumn`,
their dialect classes and traits, and the forwarders. The enums follow `query-types`. They are what PHP code fills with
fluent calls, and they validate as they are filled.

`$schema->table($name)` returns the package's own `Table\<Dialect>`, holding the schema. When the
table calls back (`compileCreate($this)`), the schema reads it through its property slots, which
it finds by name once a request for each class, builds the crate's blueprint and compiles it. The
statement it returns is the package's `Builder\Statement`, carrying the closure given to
`setExecutor()`. A view's query is still a PHP builder: the schema calls its `build()`, passes the
SQL to the crate and keeps the bindings as PHP built them.

A statement takes 7% to 22% less time than PHP's on the Alpine image, and 16% to 28% less on
macOS: a `CREATE TABLE` of 18 columns is 6.0 microseconds against PHP's 6.5 on Alpine. The margin is
small because PHP compiles DDL by string concatenation, which it does well, and the extension has
to read the blueprint out of PHP objects first. Three things got it under PHP's time, having started
28% over it on Alpine:

- The extension allocates with mimalloc. More than half of a `compileCreate()` was `malloc` and
  `free`, and musl's are slow. This is the allocator of all the extension's Rust code. PHP's own
  allocations stay with PHP's, and libheif and libwebp, which are C, keep libc's.
- The crate writes a column's definition into one string, where it joined a list of parts.
- A `Statement` is made by setting its properties, which is all its constructor does. Calling a PHP
  constructor from Rust costs more than `new` does in PHP.

Only DDL calls a schema, and the statement then takes the database milliseconds. What this part
buys is that `crates/utopia/query`'s DDL is checked against PHP's, statement for statement, before
anything written in Rust relies on it.

SQL names and text are bytes to PHP, so they are widened going into the crate and narrowed coming
out, as the AST's are. MongoDB's statements are JSON, so its strings must be UTF-8.

The corpus adds, for all five dialects: 97 blueprints, one for each column factory, modifier,
index, key, check, alteration, partitioning and engine option, compiled as `CREATE` and as
`ALTER`; every column type at six sizes, added and modified, and as a `Column` made directly with
ten sets of arguments; 37 default values at four `precision` settings; 31 names (qualified, empty,
quoted, with every quote character, with bytes that are not UTF-8, with Unicode spaces) in each of
35 places a blueprint or a statement holds one; tables with properties set past the fluent
methods; a table made by each dialect compiled by every schema; every other public method with
every name, both flags and arguments of every wrong type; `createIndex()` with 33 sets of options,
foreign keys with every action, procedures, triggers at every timing and event, collations, types,
sequences and comments; views over six builders with their bindings; the executor, on a schema, a
clone and a statement; and the signatures, parents and interfaces of the classes. The database
library's unit tests that create collections, attributes or indexes give the same results on both.
The corpus asserts six known differences:

- The classes have the public methods only. PHP's dialects are built from protected steps
  (`quote()`, `compileColumnType()`, `compileColumnDefinition()` and others) that a subclass can
  override or call, and the abstract `Schema` holds the shared ones. Here a schema compiles a
  statement whole, so a subclass can override a public method but not a step, and a dialect written
  in PHP has nothing in `Schema` to build on. Nothing in Appwrite, Cloud or the database library
  subclasses a schema.
- The `Feature` interfaces declare no methods. ext-php-rs checks a class's methods against its
  interface's when PHP starts, and these classes return their statements untyped. Every class has
  every method of the interfaces it implements, and `instanceof` answers as before.
- A schema reads the whole blueprint before it compiles. PHP reads only what the statement uses.
  They differ only on a blueprint holding what its fluent methods refuse, such as a half-made
  `CheckConstraint`, which takes a subclass or reflection to make: PHP compiles an `ALTER` that does
  not write the check, and the extension throws.
- An index length must be a number. PHP writes whatever it is given between the parentheses.
- A procedure parameter's direction must be a `ParameterDirection`. PHP reads `->value` off
  anything, with a warning.
- MongoDB refuses a string that is not UTF-8 when it reads it, with the `JsonException` that
  `json_encode()` throws. PHP throws it only if the statement uses the string.

The executor closure is held in Rust, where PHP's cycle collector does not look. A closure that
reaches its own schema (`$schema->setExecutor(fn () => $schema)`) is freed at the end of the
request, not before. The database library's executor is bound to the database, which does not keep
the schema.
### The builders

`Builder\MySQL`, `MariaDB`, `PostgreSQL`, `SQLite`, `ClickHouse` and `MongoDB`, with the abstract
`Builder` and `Builder\SQL` above them, the `Compiler` interface and the 51 `Feature\*` interfaces.
They register with the rest of `query`.

Every public and protected method PHP's builders have is native, with PHP's signature. The corpus
compares each public one, and the interfaces each builder implements.

What a subclass can rely on:

- A protected method it overrides is the one the build calls, in the order PHP calls them: `build()`,
  the `compile*()` methods, the clause hooks, the validators and every other helper, 77 in all,
  `quote()` and `getBindingValues()` among them.
  `parent::compileFilter()` runs the native one. An override is handed the package's own objects: a
  `Query`, a `Case\Expression`, a `Statement`, a `ParsedQuery`, and `$parts` by reference. Nothing
  is converted for a method no subclass overrides.
- `createTokenizer()` and `createAstSerializer()` are among them: `toAst()` reads a CTE with the
  tokenizer a subclass returns, and `fromAst()` writes what stays raw SQL with its serializer.
- `bindings`, `pendingQueries` and `resolvedAttributeCache` are protected properties it reads,
  assigns and changes in place (`$this->pendingQueries[] = $query`), as the package's own traits do.
  PHP is handed a copy the builder holds, and the next native call reads it back.
- Its constructor need not call the parent's, which PHP's builders have none of.
- It can override a public method with PHP's own types. Fluent methods return `static`,
  `build()` returns `Statement`, `select()` takes `array|string`.
- `static::fromAst()` returns a builder of the class it was called on.

Four things happen after every extension has registered its classes, in PHP's post-startup hook,
because `#[php_class]` cannot say them: fluent return types become `static`, unions and returned
classes replace `mixed`, the builders implement their interfaces, and PHP creates a builder, or a
`Query`, with its state already in it. An interface takes its signatures from the native methods,
so the two cannot disagree.

Known differences:

- `compileWhereClauses()`, `compileOrderAndLimit()` and `buildAfterJoinsClause()`, called on their
  own, group the builder's own queries, whatever `ParsedQuery` they are handed. An override is
  handed the one PHP's `Query::groupByType()` makes of them.
- `getSpatialTypeFromWkt()` and `quoteLiteral()` can be overridden to no effect, as in PHP, where no
  builder calls them.
- `validateAndGetColumns()` with no rows is a `ValidationException`. PHP warns and then fails on
  the missing row.
- The other protected properties of PHP's builders (`table`, `unions`, `lockMode` and about fifty
  more) do not exist, so a subclass that composes one of the package's `Builder\Trait\*` traits
  works only when the trait touches nothing but `pendingQueries` and `bindings`.
- An override is handed a `Query` or a `JoinBuilder` built from the builder's own, not the object
  the caller passed in.
- A cursor row that is an object is read when `cursorAfter()` is called. PHP reads it when it builds.
- `resolvedAttributeCache` has no order.
- The classes declare a constructor and no `__clone()`. PHP's declare the reverse.

Four things checked them. `tests/query-builders.php` was a corpus like the others: 15,827 cases,
the same on PHP and on the extension. The package's own tests pass on the native builders; two
that read the PHP class's source and private state were removed with it, leaving 5,826. utopia-php/database
10.2.3 subclasses four of the builders, overrides 23 of their methods and serializes queries for its
cache keys. Its 13,217 unit tests give the same result on the native builders as on PHP.
`tests/query-coroutines.php` builds 720 statements in Swoole coroutines whose overrides and
callbacks sleep in the middle of a build, so builds interleave on one thread. Each builder carries
the PHP object that owns it for that reason: kept per thread, 476 of the 720 lost their overrides.

Run by hand on 2026-11-23, on the Alpine image built for arm64, and not part of CI:

- Appwrite's `Databases` and `TablesDB` E2E suites on the compose stack with the switch on in every
  service, on PostgreSQL and on MariaDB: 3,949 tests on each, 865 skipped and three failed. The
  three need the embedding service, and fail the same way with the switch off.
- Both corpora and the coroutine test under valgrind, with PHP on the system allocator: no invalid
  read, write or free in the builders, and the same warnings as the PHP classes give. The `query`
  corpus reports 19 invalid accesses, all on the stack `stacker` grows for a deep AST, which
  valgrind does not know is a stack.
- 400,000 rounds of 25 builds, clones, callbacks, failures and serialization in one process, alone
  and across eight coroutines: resident memory is flat from the first sample to the last.

CI's E2E lanes leave the switch off, so they run the PHP classes.

Microseconds per call, release build, OPcache on, no JIT, an M-series Mac, median of seven runs.
A read is five queries and three columns. `Database\*` is utopia-php/database 10.2.3's subclass.

| operation | PHP | Rust | Rust/PHP |
|---|---:|---:|---:|
| read, `Builder\MySQL` | 10.88 | 3.74 | 0.34 |
| read, `Database\Builder\MySQL` | 10.76 | 3.82 | 0.36 |
| read, `Builder\PostgreSQL` | 10.65 | 3.65 | 0.34 |
| read, `Database\Builder\Postgres` | 11.25 | 6.31 | 0.56 |
| read, `Database\Builder\SQLite` | 11.00 | 4.87 | 0.44 |
| read, `Builder\ClickHouse` | 8.73 | 3.56 | 0.41 |
| read, `Builder\MongoDB` | 6.65 | 4.46 | 0.67 |
| join, aggregate, group, having | 9.55 | 2.91 | 0.30 |
| update | 3.56 | 1.91 | 0.54 |
| delete | 2.74 | 1.29 | 0.47 |
| insert, one row | 2.14 | 1.49 | 0.70 |
| insert, ten rows | 7.41 | 6.80 | 0.92 |
| upsert | 2.21 | 1.73 | 0.78 |
| a new builder, `from()`, `build()` | 1.89 | 0.90 | 0.48 |

The database library's Postgres and SQLite builders override `compileFilter()` and its helpers in
PHP, so each filter crosses into PHP and back. An insert is mostly its rows crossing from PHP: ten
rows take almost as long as PHP's own.

## Utopia\Validator\Validator

Over `crates/utopia/validators`, always registered with every validator below. Once the extension
had served them in every Cloud region (appwrite-labs/cloud#7503), the PHP classes were removed from
`packages/validators`, which now requires `ext-utopia` like `packages/image` and keeps their
signatures in `stubs/Validators.php`, the aliases of the old names (`src/compat.php`) and the
PHPStan extension, which stay PHP; 2.0.x on Packagist is the last release with the validators in
PHP. `packages/validators/tests` run on the extension.

The abstract base of every validator has its seven `TYPE_*` constants and its four abstract
methods. It holds nothing, so Appwrite's and utopia-php/database's validators extend it as they
would extend `Exception`. `src/validators/mod.rs` builds it with ext-php-rs's `ClassBuilder`
rather than `#[php_class]`: that macro gives a class a Rust object and a public `__construct` that throws
without a Rust constructor, which a subclass without a constructor of its own would inherit. Built
by hand it has neither, as in PHP: `new` on a subclass, `parent::__construct()` (an `Error`),
clone, `var_dump()` and serialization behave as on the PHP base.

They were ported in batches, each canaried behind its own switch and compared with the PHP
classes by a parity corpus, removed with them. The base has no known difference: `isValid()`'s
`$value` is untyped, as in PHP (ext-php-rs types every argument it builds; the binding clears the
type in the engine's copy after registration).

## Utopia\Validator's scalar validators

`Boolean`, `Integer`, `FloatValidator`, `Numeric`, `Range` (a `Numeric`), `Port`, `HexColor` and
`Wildcard`. Nothing outside the package extends them.

`src/validators/scalar.rs` builds them by hand like the base: a class has a constructor only where
PHP's has one, and no Rust object. What a PHP constructor keeps is in real typed protected
properties, declared as `packages/validators` declared them (types, defaults, order, promoted
parameters), so a subclass reads and writes them with their type checks, and `var_dump()`,
`(array)`, `==`, `clone`, `serialize()`, `unserialize()` and reflection see what they see in PHP.
Methods read the properties on every call, in PHP's order (an uninitialized one throws the same
`Error`), straight from the object's slot on an object of the class itself and through the engine
otherwise. Arguments go through the engine's own conversions, and a rejected one throws the
`TypeError` or `ArgumentCountError` of a userland function, `called in` file and line included.
`src/classes/engine.rs` holds the engine calls ext-php-rs does not wrap, which are worth
proposing upstream: typed property declarations, union and untyped argument types (the engine
copies a typed method's argument info at registration, so they are patched in its copy after the
inheritance checks), and `FunctionHandler`, which is not exported.

The scalar validators have no known difference from the PHP classes they replaced: only
`isInternal()`, the file, the doc comments and the methods' attributes (`#[\Override]`) differ, by
construction.

## Utopia\Validator's text validators

`Text`, `Identifier` (a `Text`), `WhiteList`, `Contains` and `Label`. Outside the package, Appwrite's
`Compute\Validator\VariableKey` and `Database\Validator\Filename` extend `Text`; they read its
protected `$length` and call `parent::__construct()`, `parent::getDescription()` and
`parent::isValid()`, and work unchanged.

`src/validators/text.rs` builds them by hand like the scalar validators (shared helpers in
`src/classes/leaf.rs`), with their state in real typed protected properties, read in PHP's
order. `Text`'s `NUMBERS`, `ALPHABET_UPPER` and `ALPHABET_LOWER` are persistent immutable arrays, and
`Label::MAX_LENGTH` is a typed (`int`) constant; each class's own constants come before the ones it
inherits, as PHP orders them. Comparisons with the PHP values a validator holds go through the
engine: the loose `in_array()` of `Text`'s allow list and of `WhiteList` (`zend_compare`, or bytes
when two strings cannot both be numeric), `WhiteList`'s strict `in_array()` (`zend_is_identical`),
and `(string)` of a list item or a pattern, and `implode()` (`zval_get_string_func`, with its
`Array to string conversion` warning and its `Error` for an object without `__toString()`). A non-strict
`WhiteList` copies its list with the engine (`zend_array_dup`, keys and order kept) and lowers the
values in place. `Text`'s blank check and `Contains`'s case folding are `php-std`'s PCRE2 and
`mb_strtolower()`, PHP's own.

Known differences from the PHP classes they replaced:

- The native classes run their regular expressions without PHP's `preg_*` functions, so they leave
  `preg_last_error()` as it was: after `Text`'s blank check on bytes that are not UTF-8 it is not
  `PREG_BAD_UTF8_ERROR`, and after `Identifier::isValid()` it is not reset.

A warning PHP raises inside a method (`Array to string conversion`) names the caller's file and line,
since the class has no PHP source.

## Utopia\Validator's network validators

`Hostname`, `Domain` (the validator, not `Utopia\Domains\Domain`), `Host`, `IP`, `URL` and
`Phone`. Outside the package, Appwrite's `Network\Validator\PublicURL` extends `URL`: it calls `parent::__construct()`, `parent::isValid()` and `parent::getDescription()`, and
works unchanged.

`src/validators/network.rs` builds them by hand like the scalar and text validators, with their state
in real typed protected properties (`IP`'s `$type` declared in the class body, the rest promoted),
read in PHP's order; `Domain::createRestriction()` and `Phone::normalize()` are static methods, and
`URL::isPrivateUseSchemeURI()` stays private (a subclass's method of that name does not replace it).
`filter_var()` (`FILTER_VALIDATE_URL`, `IP` and `DOMAIN`), `parse_url()` and
`Uri\Rfc3986\Uri::parse()` run as `php-std`'s ports of PHP 8.5's; a value that is not a string
reaches `filter_var()` as PHP converts it (a `Stringable` once per conversion, as often as PHP;
`NAN` with its warning). What PHP does with the values a validator holds goes through the engine: `Domain`'s restrictions (`zend_fetch_dimension_const` for `$restriction['key']`, with its
`Undefined array key` and `Trying to access array offset` warnings, its errors and `ArrayAccess`;
`add_function` for `$levels + 1` and the strict `explode()` limit's `TypeError`; `foreach` over an
array, a `Traversable`, an object's visible properties, or its warning), `(string)` casts, and a
`Hostname` allow-list entry that is not a string (`str_starts_with()` and `substr()` called as
`Hostname.php`, without strict types, calls them).

Known differences from the PHP classes they replaced:

- `Phone` runs its regular expressions without PHP's `preg_*` functions, so `isValid()` and
  `normalize()` leave `preg_last_error()` as it was.

## Utopia\Validator's composing validators

`Nullable`, `ArrayList`, `AllOf`, `AnyOf`, `NoneOf`, `Multiple`, `Assoc`, `JSON`,
`JSON\ArrayValidator`, `JSON\ObjectValidator`, `JSON\FCM` and `Globstar`. Nothing outside the
package extends them. The validators they wrap are whatever they are given: PHP (Appwrite's, utopia-php/database's) or the
extension's.

`src/validators/compose.rs` builds them by hand like the leaf validators, with their state in real
typed properties declared as `packages/validators` declared them: `$validator` typed `Validator`,
`AllOf`'s `?Validator $failedRule` in the class body, `Multiple`'s untyped `$rules`, `Globstar`'s
`private readonly array $patterns`, `FCM`'s `private ?string $error` and private typed array
constants, and the private methods (`hasValidLength()`, `isNonEmptyString()`, `isHttpsUrl()`,
`match()`, `matchGlobstar()`). A wrapped validator is called as PHP calls it, through its object's
`get_method` handler from the calling class's scope (a subclass's override, `__call()`, PHP's
`Error` for a private or missing method) and `zend_call_known_function`: same order, same number of
calls, same short-circuits, and its exceptions pass through untouched. Its results are checked as
the PHP method's return type checks them (`Nullable` and `ArrayList` come from `strict_types` files,
so a non-bool `isValid()` there is a `TypeError`; elsewhere it converts, `NAN` with its warning);
`AllOf`, `AnyOf` and `NoneOf` take anything with an `isValid()`, as PHP's `foreach` does, and
record it in `$failedRule` with the property's type check. `Multiple`'s constructor calls
`$this->addRule()`, so a subclass's override runs, and `addRule()` appends as `$this->rules[] =`
does to whatever a subclass left there (`ArrayAccess::offsetSet()`, the `false` deprecation, the
errors). `getDescription()`'s numbering is the engine's `++$key`. `json_decode()`, `json_encode()`,
`json_last_error()`, `filter_var()`, `parse_url()`, `get_object_vars()` and `preg_match()` are
PHP's own, called through the engine, so `json_last_error()` and `preg_last_error()` after a call,
and `preg_match()`'s warnings for a broken character class, are PHP's. `Globstar` builds its regular
expression in `crates/utopia/validators` (a port of `matchGlobstar()` and of `preg_quote()`), and
casts each pattern as often as PHP does (a `Stringable` pattern counts them).

Known differences from the PHP classes they replaced:

- A `TypeError` for an argument the class passes to its own method (`Multiple`'s constructor
  handing `addRule()` a rule that is not a `Validator`; `Globstar::match()` given a `null` or an
  array pattern) ends at "given": PHP's adds ", called in …/Multiple.php on line N", and the
  extension's class has no PHP source to name.

## Utopia\Auth\Hash and the password hashes

The abstract `Utopia\Auth\Hash` and its eight hashes, `Argon2`, `Bcrypt`, `MD5`, `PHPass`,
`Plaintext`, `Scrypt`, `ScryptModified` and `Sha`, always registered, over
`php-std` (`password_hash()`, `password_verify()`, `crypt()`, `hash()`, `base64_*()`,
`mb_convert_encoding()`) and `crates/utopia/auth` (PECL `scrypt()`, Firebase's modified scrypt, phpass).
`crypt()`, bcrypt's `password_verify()` and `md5()` run the C that ext/standard exports
(`php_crypt()`, `PHP_MD5*`, in `src/auth/native.rs`), as PHP's own functions do: the Rust ports
give the same bytes, but php-std's blowfish is 18% slower than PHP's.
Once the extension had served them in every Cloud region (appwrite-labs/cloud#7503), the PHP
classes (`src/Hash.php` and `src/Hashes/*`) were removed from `packages/auth`, which now requires
`ext-utopia` like `packages/image` and keeps their signatures in `stubs/Hash.php`; 0.12.x on
Packagist is the last release with the hashes in PHP.

The optional `auth` library registers `Utopia\Auth\Enums\*`, `Utopia\Auth\OAuth2\*`,
`Store`, `Proof`, `Proofs\Code`, `Proofs\Token` and `Proofs\Phrase`. The proof classes
keep their selected PHP hash object and call its methods, including subclass overrides.
`Proofs\Password`, issuers, verifiers and passkeys continue to load from PHP.
Remove `auth` from the selection and restart PHP to restore the PHP definitions.
For an explicit `utopia.libraries` list, keep `auth-hashes` to retain the hash classes.

`src/auth/` builds them by hand like the validators, with the helpers they share in
`src/classes/` (`engine.rs`, `leaf.rs`). `$options` (and `PHPass::$itoa64`) are real typed
protected properties; a method PHP calls through `$this` (`setOption()` from the constructors and
`setOptions()`, `getOption()`/`getOptions()` from `hash()`, `getName()`, `hash()` from the
`verify()` that hashes again, PHPass's `getRandomBytes()` and `encode64()`) runs a subclass's override.
Options are read as PHP reads them: `password_hash()`'s checks, order and messages (`zval_get_long()`
of any option, the ignored `salt` warning), `$options['key']` with its `Undefined array key`
warning, PHPass's arithmetic on whatever its options hold (the engine's `+`, `/`, `%`, `min()`,
`intval()` and string offsets), and `Hash.php`'s `strict_types` for `setOptions()` with integer keys.

The hashes PHP made verify on the extension and the extension's verify on PHP: `Argon2`
(`$argon2id$`, `$argon2i$`) and `Bcrypt` (`$2y$`; `$2a$`, `$2b$`, `$2x$` through `crypt()`) hash with
`password_hash()`'s salt (`php_password_make_salt()`) and verify with `password_verify()`; `PHPass`
makes blowfish (`$2a$`) and portable (`$P$`, with `$H$` accepted) hashes, and verifies MD5-crypt,
SHA-crypt, DES and extended DES through `crypt()`. `MD5`, `Sha`, `Plaintext`, `Scrypt`,
`ScryptModified` and `PHPass`'s portable hash compare with `hash_equals()`'s constant time.

Argon2 is `php-std`'s own (`src/argon2.rs`), not the `argon2` crate's, which fills lanes one after
the other unless rayon's process-wide pool fills them: like libargon2, it fills each slice's lanes
on threads of their own (`std::thread::scope`), joined before the next slice, so a hash or verify
with the default 3 threads takes PHP's wall-clock time rather than twice it. Its unit tests check
it against the `argon2` crate and the reference implementation's example.

They were canaried behind their own switch and compared with the PHP classes by a parity corpus
(1,374 lines: reflection, the option API, every hash scheme PHP makes and verifies, malformed
hashes, subclass overrides, dumps, clones and serialization), removed with them. Known differences
from the PHP classes they replaced, which no caller depends on:

- `setOptions()` with an integer key throws `Hash.php`'s `TypeError` without PHP's
  `, called in .../Hash.php on line N`.
- `Scrypt` and `ScryptModified` work without the PECL `scrypt` extension, where PHP throws
  `RuntimeException('The scrypt extension is required...')`; a key length PHP cannot allocate is a
  fatal error there and `false` here (then `RuntimeException`).
- `Argon2` refuses more than 4 GiB of memory with `ValueError('Memory allocation error')`, where
  libargon2 tries to allocate it.
- `PHPass::getRandomBytes()` reads `/dev/urandom` without consulting `open_basedir`.
- `Argon2` fills at most 16 lanes at once, where libargon2 starts a thread for every lane; the
  hash is the same.

## Benchmarks

Every class's PR carries a benchmark against the PHP class. `crates/extension/bench/<name>.php`
times one implementation; `run.py` runs it on both, alternating, and prints the medians:

```sh
cargo build --release -p utopia-extension
python3 crates/extension/bench/run.py crates/extension/bench/<name>.php . target/release/libutopia.so 5
```

## Utopia\Image\Canvas and Utopia\Image\Font

Over `crates/utopia/image`, with the signatures in `packages/image/stubs/Canvas.php`. The value
objects a canvas takes (`Limits`, `Blank`, `Transform`, `Border`, `Point`, `Path`, `Text`) and the
`Format` and `Gravity` enums are plain PHP in `packages/image/src`; the binding reads their public
properties.

```php
$bytes = (new Canvas($data, new Limits(width: 16000, height: 16000)))
    ->apply(new Transform(width: 300, height: 300, border: new Border(2, '#ff0000'), radius: 20))
    ->encode(Format::Webp, quality: 80);
```

- **Immutable.** `apply()` and `draw()` return a new canvas that shares the source bytes. Both
  classes are final and readonly, with no static methods, and cannot be cloned or serialized.
- **Lazy.** The constructor reads the header: `width`, `height`, `orientation` and `format` cost
  no decode. `encode()` decodes, runs every step and writes the result in one pass, so a file with
  a sound header and damaged pixel data fails there.
- **Limits belong to a canvas.** Width, height and decoded bytes are bounded by the `Limits` it was
  made with (16,000 pixels a side and 512 MiB when none is given); there is no global setting and
  no "unlimited". `Limits::$formats` narrows which formats are read at all.
- **Bytes out only.** There is no method that writes to a path. No metadata is written.
- **Drawing.** `draw(new Path(...))` fills SVG path data; `draw(new Text(...))` draws one line from
  a `Font`, without kerning or shaping. That is how the fallback, initials and QR avatars are made.

`crates/extension/tests/canvas.php` runs without Composer; `packages/image/tests` is the full
suite, and is skipped where the extension is not loaded.

The extension turns on the crate's `libwebp` and `libheif` features, so it needs
libheif's headers to build (`libheif-dev`) and the library at run time; libwebp is
built from source. AVIF and HEIC follow the system's libheif: Appwrite's base image decodes both,
encodes AVIF, and has no HEVC encoder, so HEIC output is unavailable unless `libheif-x265`
(GPL-2.0-or-later) is installed.

How it behaves inside a Swoole worker:

- **Errors.** One hierarchy: `Exception\ImageException` and
  its `UnsupportedFormatException`, `CorruptImageException` and `LimitExceededException`
  for what an image or the system makes fail, `\InvalidArgumentException` for an argument
  that could never work. The classes load from the Composer package (without it they are
  `\Exception`).
- **Panics.** A panic in a Rust codec is caught and thrown as a PHP `Error` whose message
  starts with `Rust panic:`; the worker keeps running. The release profile must not set
  `panic = "abort"`.
- **Threads and forks.** The extension starts no thread pool. `Argon2` fills its lanes on scoped
  threads that are joined before the call returns, as libargon2's are, so none is left when the
  worker forks. The pure-Rust AVIF encoder
  (the crate's default `ravif` feature) is left out: with its pool, a process that had
  encoded an AVIF and then forked left the child waiting forever on its next encode.


`crates/utopia/php-std` here holds only the functions `utopia-image` calls, copied
unchanged from the full crate on `feat/rust-utopia-conversion`.
