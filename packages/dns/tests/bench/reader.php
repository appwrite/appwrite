<?php

/**
 * Time reading live zones from their nameservers.
 *
 *   php tests/bench/reader.php example.com example.org
 *   RUNS=5 CONCURRENCY=20 php tests/bench/reader.php example.com
 */

require __DIR__ . '/../../vendor/autoload.php';

use Utopia\DNS\Batch;
use Utopia\DNS\Zone\Reader;

$runs = max(1, (int) (getenv('RUNS') ?: 3));
$concurrency = max(1, (int) (getenv('CONCURRENCY') ?: 10));

foreach (array_slice($argv, 1) as $zone) {
    $servers = [];
    foreach (dns_get_record($zone, DNS_NS) ?: [] as $nameserver) {
        foreach (dns_get_record($nameserver['target'], DNS_A | DNS_AAAA) ?: [] as $address) {
            $servers[] = $address['ip'] ?? $address['ipv6'];
        }
    }

    $times = [];
    $records = 0;
    for ($run = 0; $run < $runs; $run++) {
        $start = microtime(true);
        $records = count(new Reader($servers, new Batch($concurrency))->read($zone));
        $times[] = microtime(true) - $start;
    }
    sort($times);

    printf("%-24s %4d records   median %.2fs   min %.2fs   max %.2fs\n", $zone, $records, $times[intdiv($runs, 2)], $times[0], end($times));
}
