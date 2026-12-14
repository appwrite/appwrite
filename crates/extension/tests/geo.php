<?php

// Utopia\Geo\Database: the embedded country database, through the extension. Geo has no package
// and never had a PHP class, so this checks its answers directly. Prints `ok` and exits 0, or
// names each failed check on stderr and exits 1.

use Utopia\Geo\Database;

$failed = 0;
$check = function (string $name, mixed $actual, mixed $expected) use (&$failed): void {
    if ($actual !== $expected) {
        fwrite(STDERR, $name . ': ' . json_encode($actual) . ', expected ' . json_encode($expected) . PHP_EOL);
        $failed++;
    }
};

$check('IPv4', Database::lookup('8.8.8.8'), ['countryCode' => 'US', 'continentCode' => 'NA']);
$check('IPv6', Database::lookup('2a00:1450:4001:800::200e')['continentCode'] ?? null, 'EU');
$check('IPv4-mapped IPv6', Database::lookup('::ffff:8.8.8.8'), Database::lookup('8.8.8.8'));

// No country is known for a private, reserved or unallocated address.
foreach (['0.0.0.0', '10.0.0.1', '127.0.0.1', '192.168.1.1', '::1', 'fe80::1'] as $ip) {
    $check($ip, Database::lookup($ip), null);
}

// A string that is not an IP address is unknown too, whatever its bytes.
foreach (['', 'localhost', '8.8.8', '8.8.8.8 ', '8.8.8.8/32', "8.8.8.8\0", "\xff\xfe", str_repeat('1', 4096)] as $ip) {
    $check(json_encode($ip) ?: 'bytes', Database::lookup($ip), null);
}

$edition = Database::edition();
$check('edition', strlen($edition) === 7 && $edition[4] === '-' && ctype_digit(str_replace('-', '', $edition)), true);
$check('attribution', str_contains(Database::attribution(), 'DB-IP'), true);

try {
    new Database();
    $check('constructor', 'constructed', 'thrown');
} catch (Exception) {
}

// The same array is not shared between calls: changing one answer leaves the next intact.
$first = Database::lookup('8.8.8.8');
$first['countryCode'] = 'XX';
$check('a fresh array per call', Database::lookup('8.8.8.8')['countryCode'], 'US');

if ($failed > 0) {
    exit(1);
}
echo 'ok', PHP_EOL;
