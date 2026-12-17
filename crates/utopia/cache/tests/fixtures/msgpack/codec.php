<?php

/**
 * Writes codec.json: cache entries as `Codec\MessagePack` stores them, built here from its
 * definition so both runtimes are checked against the same bytes:
 *
 *   "\xF5M" . "\x01" . flags . payload
 *
 * where payload is `msgpack_pack($value)` (PECL msgpack, default ini) and, when that is 1024
 * bytes or more, `gzcompress($payload, 1)` with flags = 1. Each value is also given as igbinary,
 * which carries every PHP type exactly. tests/msgpack.rs decodes each entry to its value and
 * encodes each value back: byte for byte below the threshold, and to an entry that decodes to
 * the same value above it (zlib and Rust's deflate pick different but equivalent bytes).
 *
 *   docker run --rm -v "$PWD:/src" -w /src php:8.5-cli-alpine sh -c \
 *     'apk add --no-cache $PHPIZE_DEPS && pecl install igbinary msgpack-3.0.1 \
 *      && docker-php-ext-enable igbinary msgpack \
 *      && php crates/utopia/cache/tests/fixtures/msgpack/codec.php' \
 *     > crates/utopia/cache/tests/fixtures/msgpack/codec.json
 */

function entry(mixed $value): string
{
    $payload = msgpack_pack($value);
    return strlen($payload) >= 1024 ? "\xF5M\x01\x01" . gzcompress($payload, 1) : "\xF5M\x01\x00" . $payload;
}

$fixtures = __DIR__ . '/../../../../php-std/tests/fixtures/igbinary';
$user = igbinary_unserialize(file_get_contents("$fixtures/user.igb"));
$withPrefs = $user;
$withPrefs['data']['value']['prefs'] = new stdClass();

$cases = [
    'hello' => 'hello',
    'record' => ['time' => 1796000000, 'data' => ['epoch' => 'e1', 'field' => 'default', 'value' => ['$id' => 'x']]],
    'user' => $user,
    'user with empty prefs' => $withPrefs,
    'just under the threshold' => str_repeat('a', 1020),
    'at the threshold' => str_repeat('a', 1021),
    'definition-20' => igbinary_unserialize(file_get_contents("$fixtures/definition-20.igb")),
    'definition-80' => igbinary_unserialize(file_get_contents("$fixtures/definition-80.igb")),
];

$out = ['generator' => sprintf('PHP %s, msgpack %s, igbinary %s, zlib %s', PHP_VERSION, phpversion('msgpack'), phpversion('igbinary'), ZLIB_VERSION), 'cases' => []];
foreach ($cases as $name => $value) {
    $entry = entry($value);
    $flags = ord($entry[3]);
    $payload = substr($entry, 4);
    if ($flags === 1) {
        $payload = gzuncompress($payload);
    }
    if (var_export(msgpack_unpack($payload), true) !== var_export($value, true)) {
        fwrite(STDERR, "PHP does not round-trip: $name\n");
        exit(1);
    }
    $out['cases'][] = ['name' => $name, 'igbinary' => bin2hex(igbinary_serialize($value)), 'entry' => bin2hex($entry)];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
