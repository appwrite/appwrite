<?php

// Times utopia-php/system's System: getEnv(), which Appwrite and Cloud call everywhere, and the
// cheap machine facts: `python3 crates/extension/bench/run.py crates/extension/bench/system.php .
// <utopia.so> 5`.

require __DIR__ . '/../../../vendor/autoload.php';

use Utopia\System\System;

// A run meant for the extension that gets the PHP class would time PHP against PHP.
$internal = (new ReflectionClass(System::class))->isInternal();
$libraries = array_filter(array_map(trim(...), explode(',', (string) ini_get('utopia.libraries'))), fn (string $name): bool => $name !== '');
$switched = array_map(trim(...), explode(',', (string) getenv('_APP_EXTENSION_LIBRARIES')));
$requested = $libraries === [] ? in_array('system', $switched, true) : in_array('system', $libraries, true);
if ($internal !== $requested) {
    fwrite(STDERR, 'system is ' . ($requested ? '' : 'not ') . 'switched on, but the other implementation loaded' . PHP_EOL);
    exit(1);
}

/** Nanoseconds per call of $run, the best of 7 batches of $n. */
function measure(int $n, callable $run): float
{
    $run();
    $best = INF;
    for ($batch = 0; $batch < 7; $batch++) {
        $start = hrtime(true);
        for ($i = 0; $i < $n; $i++) {
            $run();
        }
        $best = min($best, (hrtime(true) - $start) / $n);
    }

    return $best;
}

putenv('_APP_BENCH_SET=https://cloud.appwrite.io/v1');
putenv('_APP_BENCH_ZERO=0');

$results = [
    'getEnv(set)' => measure(1000000, fn () => System::getEnv('_APP_BENCH_SET')),
    'getEnv(set, default)' => measure(1000000, fn () => System::getEnv('_APP_BENCH_SET', 'default')),
    'getEnv(missing, default)' => measure(1000000, fn () => System::getEnv('_APP_BENCH_MISSING', 'default')),
    'getEnv(missing)' => measure(1000000, fn () => System::getEnv('_APP_BENCH_MISSING')),
    'getEnv("0", default)' => measure(1000000, fn () => System::getEnv('_APP_BENCH_ZERO', 'default')),
    'getOS' => measure(200000, fn () => System::getOS()),
    'getArchEnum' => measure(200000, fn () => System::getArchEnum()),
    'isX86' => measure(200000, fn () => System::isX86()),
    'getCPU' => measure(20000, fn () => System::getCPU()),
    'getMemoryTotal' => measure(20000, fn () => System::getMemoryTotal()),
];
$results['peak memory MB'] = round(memory_get_peak_usage() / 1048576, 1);

echo json_encode($results), PHP_EOL;
