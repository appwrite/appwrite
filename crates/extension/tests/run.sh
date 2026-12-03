#!/bin/sh
# Parity corpus of every switchable library (see README) against its PHP package,
# alone and with all on; then the package tests of the classes that have no PHP left.
set -eu

tests=crates/extension/tests
# php --ri utopia lists every library with its kind: "<name> => stable|switchable => yes|no".
every=$(php --ri utopia | awk -F ' => ' '$2 == "stable" || $2 == "switchable" { print $1 }' | paste -sd, -)
libraries=$(php --ri utopia | awk -F ' => ' '$2 == "switchable" { print $1 }')
all=$(echo "$libraries" | paste -sd, -)
[ -n "$every" ] || { echo "php --ri utopia lists no library" >&2; exit 1; }
# Every library but $1, for utopia.libraries.
without() {
    echo ",$every," | sed "s/,$1,/,/; s/^,//; s/,\$//"
}
output=$(mktemp -d)
trap 'rm -r "$output"' EXIT

php --ri utopia > /dev/null
php "$tests/canvas.php" > /dev/null
# DSN has no PHP left to compare with: its getters (hand-written handlers) against the output
# they gave through ext-php-rs.
php "$tests/dsn-getters.php" > "$output/dsn-getters.jsonl"
diff "$tests/dsn-getters.expected" "$output/dsn-getters.jsonl"
php -d opcache.enable_cli=1 "$tests/dsn-getters.php" > "$output/dsn-getters.opcache.jsonl"
diff "$tests/dsn-getters.expected" "$output/dsn-getters.opcache.jsonl"
# Query likewise: its hand-written getters, constructor and classify(), shared strings and arrays,
# clones and deep trees, against the output they gave through ext-php-rs.
php "$tests/query-handlers.php" > "$output/query-handlers.txt"
diff "$tests/query-handlers.expected" "$output/query-handlers.txt"
php -d opcache.enable_cli=1 "$tests/query-handlers.php" > "$output/query-handlers.opcache.txt"
diff "$tests/query-handlers.expected" "$output/query-handlers.opcache.txt"
vendor/bin/phpunit --no-configuration --bootstrap vendor/autoload.php packages/image/tests

for library in $libraries; do
    echo "== $library" >&2
    [ -f "$tests/$library.php" ] || { echo "missing parity corpus $tests/$library.php" >&2; exit 1; }
    case $library in
        *) suite="packages/$library/tests" ;;
    esac
    # shellcheck disable=SC2086
    _APP_EXTENSION_LIBRARIES=$library vendor/bin/phpunit --no-configuration --bootstrap vendor/autoload.php $suite
    _APP_EXTENSION_LIBRARIES= php "$tests/$library.php" > "$output/$library.php.jsonl"
    _APP_EXTENSION_LIBRARIES=$library php "$tests/$library.php" > "$output/$library.rust.jsonl"
    diff "$output/$library.php.jsonl" "$output/$library.rust.jsonl"
    [ -s "$output/$library.rust.jsonl" ] || { echo "$library corpus printed nothing" >&2; exit 1; }
done

[ -z "$libraries" ] || echo "== $all" >&2
for library in $libraries; do
    _APP_EXTENSION_LIBRARIES=$all php "$tests/$library.php" > "$output/$library.all.jsonl"
    diff "$output/$library.php.jsonl" "$output/$library.all.jsonl"
done

# The query builders when a build yields and another runs on the same thread: no build may see
# another's overrides.
echo "== query-coroutines" >&2
php "$tests/query-coroutines.php" | tail -n 1 | grep -q '"crossed":0}$' ||
    { echo "query builds crossed between coroutines" >&2; exit 1; }

# A PHP subclass of every class, cached by opcache: what the extension's defaults and constants
# must survive (opcache frees what it copies into shared memory as PHP's allocator's).
for with in "" ${libraries:+"$all"}; do
    echo "== opcache (${with:-no switches})" >&2
    _APP_EXTENSION_LIBRARIES=$with php -d opcache.enable_cli=1 "$tests/opcache.php"
done

# Every declared type as reflection reads it (Rector and PHPStan read the classes this way):
# ReflectionNamedType::getName() crashes on a type the engine cannot name.
for with in "" ${libraries:+"$all"}; do
    echo "== reflection (${with:-no switches})" >&2
    _APP_EXTENSION_LIBRARIES=$with php -r '
        foreach ((new ReflectionExtension("utopia"))->getClasses() as $class) {
            foreach ($class->getMethods() as $method) {
                $types = array_map(fn ($parameter) => $parameter->getType(), $method->getParameters());
                $types[] = $method->getReturnType() ?? $method->getTentativeReturnType();
                foreach (array_filter($types) as $type) {
                    (string) $type !== "" || exit(1);
                }
            }
        }'
done

# utopia.libraries (README, "Using it outside Appwrite"). Unset or empty, the extension registers
# exactly the classes pinned in libraries.expected (_APP_EXTENSION_LIBRARIES switches the rest on);
# set, only the libraries it names, whatever _APP_EXTENSION_LIBRARIES says.
echo "== utopia.libraries" >&2
gate="$tests/libraries.php"
_APP_EXTENSION_LIBRARIES= php "$gate" > "$output/libraries.unset"
diff "$tests/libraries.expected" "$output/libraries.unset" ||
    { echo "the default classes changed: update tests/libraries.expected" >&2; exit 1; }
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries= "$gate" | diff "$tests/libraries.expected" -
_APP_EXTENSION_LIBRARIES= php -d 'utopia.libraries= , ' "$gate" | diff "$tests/libraries.expected" -
_APP_EXTENSION_LIBRARIES= php "$gate" ini= > /dev/null
_APP_EXTENSION_LIBRARIES=$all php "$gate" > "$output/libraries.switched"
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=$every "$gate" | diff "$output/libraries.switched" -
# Edge and DNS, with _APP_EXTENSION_LIBRARIES naming what they leave out.
_APP_EXTENSION_LIBRARIES=$all php -d utopia.libraries=validators,dsn,user-agent "$gate" \
    ini=validators,dsn,user-agent \
    +'Utopia\Validator\Validator' +'Utopia\Validator\Text' +'Utopia\Validator\Domain' +'Utopia\Validator\AnyOf' \
    +'Utopia\DSN\DSN' +'Utopia\UserAgent\UserAgent' -'Utopia\Domains\Domain' -'Utopia\Emails\Email' \
    -'Utopia\Auth\Hash' -'Utopia\Auth\Hashes\Argon2' -'Utopia\Image\Canvas' -'Utopia\Image\Font' \
    -'Utopia\Locale\Locale' -'Utopia\Detector\Detector' -'Utopia\Compression\Compression' -'Utopia\Balancer\Balancer' > /dev/null
_APP_EXTENSION_LIBRARIES=$all php -d utopia.libraries=validators,dsn,domains "$gate" \
    +'Utopia\Validator\Text' +'Utopia\DSN\DSN' +'Utopia\Domains\Domain' -'Utopia\Emails\Email' \
    -'Utopia\UserAgent\UserAgent' -'Utopia\Auth\Hashes\Argon2' -'Utopia\Image\Canvas' -'Utopia\Locale\Locale' \
    -'Utopia\Detector\Detector' -'Utopia\Compression\Compression' -'Utopia\Balancer\Option' > /dev/null
# The same from a scanned .ini file, as a service's utopia.ini sets it.
mkdir "$output/conf.d"
printf 'utopia.libraries = "validators, dsn, domains"\n' > "$output/conf.d/zz-libraries.ini"
PHP_INI_SCAN_DIR="${PHP_INI_SCAN_DIR:-$(php -r 'echo PHP_CONFIG_FILE_SCAN_DIR;')}:$output/conf.d" php "$gate" \
    +'Utopia\Domains\Domain' -'Utopia\UserAgent\UserAgent' > /dev/null
php -d utopia.libraries=validators,dsn,user-agent --ri utopia | grep -q '^utopia.libraries => validators,dsn,user-agent' ||
    { echo "php --ri utopia does not show utopia.libraries" >&2; exit 1; }
# A switchable library named registers without _APP_EXTENSION_LIBRARIES; an old validators group
# name means all of them; emails needs domains (Email builds a Domain), so it brings it.
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=detector "$gate" \
    +'Utopia\Detector\Detector' -'Utopia\Compression\Compression' -'Utopia\Validator\Validator' > /dev/null
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=compression "$gate" \
    +'Utopia\Compression\Compression' -'Utopia\Detector\Detector' -'Utopia\Balancer\Balancer' > /dev/null
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=balancer "$gate" \
    +'Utopia\Balancer\Balancer' +'Utopia\Balancer\Option' +'Utopia\Balancer\Algorithm\RoundRobin' +'Utopia\Balancer\Group' \
    -'Utopia\Compression\Compression' -'Utopia\Validator\Validator' > /dev/null
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=validators-scalar "$gate" \
    +'Utopia\Validator\Integer' +'Utopia\Validator\Text' +'Utopia\Validator\URL' +'Utopia\Validator\AnyOf' > /dev/null
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=emails "$gate" \
    +'Utopia\Emails\Email' +'Utopia\Domains\Domain' -'Utopia\Validator\Validator' > /dev/null
php -d utopia.libraries=emails -r 'new Utopia\Emails\Email("a@example.com");'
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=database "$gate" \
    +'Utopia\Database\Id' +'Utopia\Database\Role' +'Utopia\Database\Permission' +'Utopia\Database\DateTime' \
    -'Utopia\Database\PermissionType' -'Utopia\Balancer\Balancer' -'Utopia\Validator\Validator' > /dev/null
# database-validators is the default, apart from database, and brings validators (the base).
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=database-validators "$gate" \
    +'Utopia\Database\Validator\Key' +'Utopia\Database\Validator\Label' +'Utopia\Database\Validator\UID' \
    +'Utopia\Validator\Validator' +'Utopia\Validator\Text' -'Utopia\Database\Id' -'Utopia\Database\Validator\Roles' > /dev/null
_APP_EXTENSION_LIBRARIES=database-validators php "$gate" +'Utopia\Database\Validator\Key' +'Utopia\Database\Id' > /dev/null
_APP_EXTENSION_LIBRARIES=database-validators php -d utopia.libraries=database "$gate" \
    +'Utopia\Database\Id' -'Utopia\Database\Validator\Key' -'Utopia\Database\Validator\UID' > /dev/null
_APP_EXTENSION_LIBRARIES= php "$gate" +'Utopia\Database\Validator\Key' +'Utopia\Database\Validator\Label' +'Utopia\Database\Validator\UID' > /dev/null
# emails-validators registers apart from emails, and brings validators (the base).
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=emails-validators "$gate" \
    +'Utopia\Emails\Validator\Email' +'Utopia\Emails\Validator\EmailCorporate' +'Utopia\Emails\Validator\EmailDomain' \
    +'Utopia\Emails\Validator\EmailLocal' +'Utopia\Emails\Validator\EmailNotDisposable' +'Utopia\Validator\Validator' \
    +'Utopia\Validator\Text' -'Utopia\Emails\Email' -'Utopia\Domains\Domain' > /dev/null
php -d utopia.libraries=emails-validators -r 'exit((new Utopia\Emails\Validator\Email())->isValid("a@example.com") ? 0 : 1);'
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=emails "$gate" \
    +'Utopia\Emails\Email' -'Utopia\Emails\Validator\Email' -'Utopia\Emails\Validator\EmailLocal' > /dev/null
# system brings nothing, and utopia.libraries can leave it out.
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=system "$gate" +'Utopia\System\System' -'Utopia\Validator\Validator' -'Utopia\DSN\DSN' > /dev/null
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=dsn "$gate" +'Utopia\DSN\DSN' -'Utopia\System\System' > /dev/null
# http-router is the default, brings nothing, and utopia.libraries without it leaves Router.php.
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=http-router "$gate" +'Utopia\Http\Router' -'Utopia\Validator\Validator' -'Utopia\System\System' > /dev/null
_APP_EXTENSION_LIBRARIES= php "$gate" +'Utopia\Http\Router' +'Utopia\DSN\DSN' > /dev/null
_APP_EXTENSION_LIBRARIES=http-router php -d utopia.libraries=dsn "$gate" +'Utopia\DSN\DSN' -'Utopia\Http\Router' > /dev/null
_APP_EXTENSION_LIBRARIES= php -d utopia.libraries=query "$gate" \
    +'Utopia\Query\NativeQuery' +'Utopia\Query\Builder\MySQL' -'Utopia\Validator\Validator' > /dev/null
# An unknown name: a startup warning naming it, and the rest of the list still applies.
warnings=$(php -d utopia.libraries=validators,bogus,dsn "$gate" +'Utopia\Validator\Text' +'Utopia\DSN\DSN' -'Utopia\Locale\Locale' 2>&1)
echo "$warnings" | grep -q 'utopia.libraries: unknown library "bogus" ignored' ||
    { echo "no warning for an unknown library: $warnings" >&2; exit 1; }
echo "$warnings" | grep -q '^ok$'

# Classes with no PHP implementation left: their packages' own tests, on the extension.
for package in user-agent domains emails validators auth detector compression balancer system; do
    echo "== $package (no PHP)" >&2
    vendor/bin/phpunit --no-configuration --bootstrap vendor/autoload.php "packages/$package/tests"
done
# Database's four classes are the extension's by default, but utopia-php/database still ships them in
# vendor/: its unit tests of them on the extension, and the corpus against the PHP classes, which
# utopia.libraries without database brings back.
echo "== database (against vendor/)" >&2
# shellcheck disable=SC2046
vendor/bin/phpunit --no-configuration --bootstrap vendor/autoload.php \
    $(printf 'vendor/utopia-php/database/tests/unit/%sTest.php ' Id Role Permission DateTime)
php -d utopia.libraries="$(without database)" "$tests/database.php" > "$output/database.php.jsonl"
php "$tests/database.php" > "$output/database.rust.jsonl"
_APP_EXTENSION_LIBRARIES=$all php "$tests/database.php" > "$output/database.all.jsonl"
diff "$output/database.php.jsonl" "$output/database.rust.jsonl"
diff "$output/database.php.jsonl" "$output/database.all.jsonl"
[ -s "$output/database.rust.jsonl" ] || { echo "database corpus printed nothing" >&2; exit 1; }
# Database's Key, Label and UID likewise, with the package's tests of them and of Roles and
# Permissions, which build them; utopia.libraries without database-validators brings the PHP back.
echo "== database-validators (against vendor/)" >&2
# shellcheck disable=SC2046
vendor/bin/phpunit --no-configuration --bootstrap vendor/autoload.php \
    $(printf 'vendor/utopia-php/database/tests/unit/Validator/%sTest.php ' Key Label UID Roles Permissions)
php -d utopia.libraries="$(without database-validators)" "$tests/database-validators.php" \
    > "$output/database-validators.php.jsonl"
php "$tests/database-validators.php" > "$output/database-validators.rust.jsonl"
_APP_EXTENSION_LIBRARIES=$all php "$tests/database-validators.php" > "$output/database-validators.all.jsonl"
diff "$output/database-validators.php.jsonl" "$output/database-validators.rust.jsonl"
diff "$output/database-validators.php.jsonl" "$output/database-validators.all.jsonl"
[ -s "$output/database-validators.rust.jsonl" ] ||
    { echo "database-validators corpus printed nothing" >&2; exit 1; }
# Router likewise, but its PHP is packages/http's own, kept for the utopia-php/http mirror: Router's,
# Route's and Http's tests (they register and match routes through it) on the extension, and the
# corpus against Router.php, which utopia.libraries without http-router brings back.
echo "== http-router (against PHP)" >&2
# shellcheck disable=SC2046
vendor/bin/phpunit --no-configuration --bootstrap vendor/autoload.php $(printf 'packages/http/tests/%sTest.php ' Router Route Http)
php -d utopia.libraries="$(without http-router)" "$tests/http-router.php" > "$output/http-router.php.jsonl"
php "$tests/http-router.php" > "$output/http-router.rust.jsonl"
_APP_EXTENSION_LIBRARIES=$all php "$tests/http-router.php" > "$output/http-router.all.jsonl"
diff "$output/http-router.php.jsonl" "$output/http-router.rust.jsonl"
diff "$output/http-router.php.jsonl" "$output/http-router.all.jsonl"
[ -s "$output/http-router.rust.jsonl" ] || { echo "http-router corpus printed nothing" >&2; exit 1; }
# packages/query/tests/E2E needs MySQL, PostgreSQL, ClickHouse and MongoDB servers.
echo "== query (no PHP)" >&2
vendor/bin/phpunit --no-configuration --bootstrap vendor/autoload.php --exclude-filter '\\E2E\\' packages/query/tests

# Compression likewise: its corpus (malformed, truncated and concatenated frames, every level's
# bytes, 64 MB inputs, reflection and subclasses) against the output pinned from the PHP classes.
echo "== compression (pinned PHP output)" >&2
php "$tests/compression.php" > "$output/compression.jsonl"
diff "$tests/compression.expected.jsonl" "$output/compression.jsonl"
php -d opcache.enable_cli=1 "$tests/compression.php" > "$output/compression.opcache.jsonl"
diff "$tests/compression.expected.jsonl" "$output/compression.opcache.jsonl"

# Balancer likewise: its corpus (reflection, every Option method, the algorithms over every kind of
# array, filters, subclasses, Group's telemetry) against the output pinned from the PHP classes.
echo "== balancer (pinned PHP output)" >&2
php "$tests/balancer.php" > "$output/balancer.jsonl"
diff "$tests/balancer.expected.jsonl" "$output/balancer.jsonl"
php -d opcache.enable_cli=1 "$tests/balancer.php" > "$output/balancer.opcache.jsonl"
diff "$tests/balancer.expected.jsonl" "$output/balancer.opcache.jsonl"

# System likewise: its corpus (reflection, every method, getEnv over every kind of name, default and
# argument, Swoole's coroutines) against the output pinned from the PHP class.
echo "== system (pinned PHP output)" >&2
php "$tests/system.php" > "$output/system.jsonl"
diff "$tests/system.expected.jsonl" "$output/system.jsonl"
php -d opcache.enable_cli=1 "$tests/system.php" > "$output/system.opcache.jsonl"
diff "$tests/system.expected.jsonl" "$output/system.opcache.jsonl"

# The email validators likewise: their corpus (reflection, 528 strings and every byte in seven
# positions, 20,000 random strings, coercion, subclasses) against the output pinned from the PHP classes.
echo "== emails-validators (pinned PHP output)" >&2
php "$tests/emails-validators.php" > "$output/emails-validators.jsonl"
diff "$tests/emails-validators.expected.jsonl" "$output/emails-validators.jsonl"
php -d opcache.enable_cli=1 "$tests/emails-validators.php" > "$output/emails-validators.opcache.jsonl"
diff "$tests/emails-validators.expected.jsonl" "$output/emails-validators.opcache.jsonl"

# Locale has no package to test, so its corpus is checked against the output pinned from the PHP
# class it replaced (utopia-php/locale).
echo "== locale (pinned PHP output)" >&2
php -d precision=-1 "$tests/locale.php" > "$output/locale.jsonl"
diff "$tests/locale.expected.jsonl" "$output/locale.jsonl"
