<?php

// Time the same operations as bin/compat bench query across the PHP extension boundary.
use Tests\Compat\Bench;
use Tests\Compat\Query\Adapter;
use Utopia\Query\Builder\ClickHouse\Format;
use Utopia\Query\Method;
use Utopia\Query\StringLiteral;

$root = dirname(__DIR__, 3);
require_once $root . '/packages/query/src/Exception.php';
require_once $root . '/packages/query/src/Exception/ValidationException.php';
if (!enum_exists(StringLiteral::class, false)) {
    require_once $root . '/packages/query/src/StringLiteral.php';
}
foreach (['Adapter', 'Benchmarks', 'Bench', 'Fault'] as $name) {
    require_once $root . "/tests/compat/php/{$name}.php";
}
require_once $root . '/tests/compat/query/Adapter.php';

$enabled = in_array('query-enums', explode(',', (string) getenv('_APP_EXTENSION_LIBRARIES')), true);
if ((new ReflectionEnum(StringLiteral::class))->isInternal() !== $enabled) {
    throw new RuntimeException('Unexpected StringLiteral implementation');
}
if (!enum_exists(Method::class, false)) {
    require_once $root . '/packages/query/src/Method.php';
}
if ((new ReflectionEnum(Method::class))->isInternal() !== $enabled) {
    throw new RuntimeException('Unexpected Method implementation');
}
if (!(opcache_get_status(false)['jit']['on'] ?? false)) {
    throw new RuntimeException('Enable OPcache CLI and tracing JIT with a nonzero buffer');
}

$results = [];
foreach ((new Adapter())->benchmarks() as $name => [, $setup]) {
    $results[$name] = Bench::measure($setup())['ns'];
}
$methods = Method::cases();
$results['classify_method'] = Bench::measure(static function () use ($methods) {
    foreach ($methods as $method) {
        $method->isFilter();
        $method->isJoin();
        $method->isAggregate();
    }
})['ns'] / count($methods);
$results['sql_function'] = Bench::measure(static function () use ($methods) {
    foreach ($methods as $method) {
        $method->sqlFunction();
    }
})['ns'] / count($methods);
if (!enum_exists(Format::class, false)) {
    require_once $root . '/packages/query/src/Builder/ClickHouse/Format.php';
}
if ((new ReflectionEnum(Format::class))->isInternal() !== $enabled) {
    throw new RuntimeException('Unexpected Format implementation');
}
foreach (Format::cases() as $format) {
    foreach ([1, 50] as $size) {
        $rows = array_fill(0, $size, ['name' => "a\tb", 'n' => 7, 'flag' => false]);
        $results[$format->name . '_' . $size] = Bench::measure(static fn () => $format->serialize($rows))['ns'];
    }
}
echo json_encode($results, JSON_THROW_ON_ERROR), PHP_EOL;
