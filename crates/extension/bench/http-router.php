<?php

// Times packages/http's Router on Appwrite's route table (tests/fixtures/http-router/appwrite.json):
// match(), which every API request runs, on the paths the API serves most, and registering the
// table: `python3 crates/extension/bench/run.py crates/extension/bench/http-router.php . <utopia.so> 5`.

require __DIR__ . '/../../../vendor/autoload.php';

use Utopia\Http\Route;
use Utopia\Http\Router;

// A run meant for the extension that gets the PHP class would time PHP against PHP.
$internal = (new ReflectionClass(Router::class))->isInternal();
$libraries = array_filter(array_map(trim(...), explode(',', (string) ini_get('utopia.libraries'))), fn (string $name): bool => $name !== '');
$switched = array_map(trim(...), explode(',', (string) getenv('_APP_EXTENSION_LIBRARIES')));
$requested = $libraries === [] ? in_array('http-router', $switched, true) : in_array('http-router', $libraries, true);
if ($internal !== $requested) {
    fwrite(STDERR, 'http-router is ' . ($requested ? '' : 'not ') . 'switched on, but the other implementation loaded' . PHP_EOL);
    exit(1);
}

/** Nanoseconds per call of $run, the best of 7 batches of $n. */
function measure(int $n, callable $run, int $calls = 1): float
{
    $run();
    $best = INF;
    for ($batch = 0; $batch < 7; $batch++) {
        $start = hrtime(true);
        for ($i = 0; $i < $n; $i++) {
            $run();
        }
        $best = min($best, (hrtime(true) - $start) / $n / $calls);
    }

    return $best;
}

$calls = json_decode(file_get_contents(__DIR__ . '/../tests/fixtures/http-router/appwrite.json'), true, flags: JSON_THROW_ON_ERROR)['calls'];
// The table's routes, made once: registering them is what is timed.
$routes = [];
$plan = [];
foreach ($calls as $call) {
    match ($call[0]) {
        'override' => $plan[] = ['override', $call[1]],
        'route' => $plan[] = ['route', $routes[$call[3]] ??= new Route($call[1], $call[2])],
        'alias' => $plan[] = ['alias', $call[1], $routes[$call[2]] ??= new Route($call[3], $call[4])],
        'wildcard' => $plan[] = ['wildcard', $call[1] === null ? null : ($routes[$call[1]] ??= new Route($call[2], $call[3]))],
    };
}
$register = function () use ($plan): void {
    Router::reset();
    foreach ($plan as $step) {
        match ($step[0]) {
            'override' => Router::setAllowOverride($step[1]),
            'route' => Router::addRoute($step[1]),
            'alias' => Router::addRouteAlias($step[1], $step[2]),
            'wildcard' => Router::setWildcard($step[1]),
        };
    }
};
$register();

$results = [
    'match GET /v1/account' => measure(200000, fn () => Router::match('GET', '/v1/account')),
    'match GET /v1/users/:id' => measure(200000, fn () => Router::match('GET', '/v1/users/6578c4fd2e3e0d37a1b2')),
    'match GET documents/:id' => measure(100000, fn () => Router::match('GET', '/v1/databases/main/collections/posts/documents/6578c4fd2e3e0d37a1b2')),
    'match POST tablesdb rows' => measure(100000, fn () => Router::match('POST', '/v1/tablesdb/main/tables/posts/rows')),
    'match GET file view' => measure(100000, fn () => Router::match('GET', '/v1/storage/buckets/default/files/6578c4fd2e3e0d37a1b2/view')),
    'match PATCH attribute' => measure(100000, fn () => Router::match('PATCH', '/v1/databases/db/collections/col/attributes/enum/status')),
    'match miss (wildcard)' => measure(100000, fn () => Router::match('GET', '/v1/nothing/here/at/all')),
    'match OPTIONS (wildcard)' => measure(200000, fn () => Router::match('OPTIONS', '/v1/account')),
    'getRoutes' => measure(500000, fn () => Router::getRoutes()),
    'preparePath' => measure(200000, fn () => Router::preparePath('/v1/databases/:databaseId/collections/:collectionId/documents/:documentId')),
    'addRoute (per call, table)' => measure(50, $register, count($plan)),
];
$results['peak memory MB'] = round(memory_get_peak_usage() / 1048576, 1);

echo json_encode($results), PHP_EOL;
