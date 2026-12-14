<?php

/**
 * Writes cases.json: values and the bytes PECL msgpack 3.0.1 packs them to (`msgpack_pack()`,
 * default ini, so `msgpack.php_only=1`), with each value also as igbinary, which carries every
 * PHP type exactly. tests/msgpack.rs reads each value from its igbinary, packs it and must get
 * the msgpack bytes byte for byte, and unpacks the msgpack bytes back to the same value.
 *
 * PECL msgpack is not in the Appwrite image yet, so this runs in stock PHP 8.5:
 *
 *   docker run --rm -v "$PWD:/src" -w /src php:8.5-cli-alpine sh -c \
 *     'apk add --no-cache $PHPIZE_DEPS && pecl install igbinary msgpack-3.0.1 \
 *      && docker-php-ext-enable igbinary msgpack \
 *      && php crates/utopia/php-std/tests/fixtures/msgpack/cases.php' \
 *     > crates/utopia/php-std/tests/fixtures/msgpack/cases.json
 */

$object = fn (array $properties) => (object) $properties;
$nested = 'deep';
for ($i = 0; $i < 40; $i++) {
    $nested = [$nested];
}
$fixtures = __DIR__ . '/../igbinary';

$cases = [
    'null' => null,
    'true' => true,
    'false' => false,
    'ints' => [0, 1, 127, 128, 255, 256, 65535, 65536, 4294967295, 4294967296, PHP_INT_MAX,
        -1, -32, -33, -128, -129, -32768, -32769, -2147483648, -2147483649, PHP_INT_MIN],
    'floats' => [0.0, -0.0, 1.0, 1.5, -2.25, 1e300, 5e-324, INF, -INF],
    'strings' => ['', 'a', str_repeat('s', 31), str_repeat('s', 32), str_repeat('s', 255),
        str_repeat('s', 256)],
    'utf-8' => "h\u{e9}llo \u{1F600}",
    'binary' => "\xff\x00\xfe\x80",
    'empty array' => [],
    'list' => [1, 'two', 3.0, null, false],
    'list of 16' => range(1, 16),
    'sparse' => [1 => 'a'],
    'gap' => [0 => 'a', 2 => 'b'],
    'negative key' => [-1 => 'n'],
    'string keys' => ['a' => 1, 'b' => [2]],
    'numeric string keys' => ['7' => 'x', '07' => 'y', '-0' => 'z'],
    'map of 15' => array_combine(array_map(fn ($i) => "k$i", range(1, 15)), range(1, 15)),
    'map of 16' => array_combine(array_map(fn ($i) => "k$i", range(1, 16)), range(1, 16)),
    'empty object' => new stdClass(),
    'object' => $object(['theme' => 'dark', 'n' => 1]),
    'object with a numeric property' => $object(['0' => 'zero', 'x' => 'y']),
    'prefs' => ['prefs' => new stdClass(), 'formatOptions' => [], 'nested' => $object(['inner' => new stdClass()])],
    'nested 40' => $nested,
];
foreach (['user', 'definition-20', 'definition-80'] as $name) {
    $cases["fixture $name"] = igbinary_unserialize(file_get_contents("$fixtures/$name.igb"));
}

$out = ['generator' => sprintf('PHP %s, msgpack %s, igbinary %s', PHP_VERSION, phpversion('msgpack'), phpversion('igbinary')), 'cases' => []];
foreach ($cases as $name => $value) {
    $packed = msgpack_pack($value);
    if (var_export(msgpack_unpack($packed), true) !== var_export($value, true)) {
        fwrite(STDERR, "PHP does not round-trip: $name\n");
        exit(1);
    }
    $out['cases'][] = ['name' => $name, 'igbinary' => bin2hex(igbinary_serialize($value)), 'msgpack' => bin2hex($packed)];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
