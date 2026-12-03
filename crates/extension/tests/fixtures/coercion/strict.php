<?php

declare(strict_types=1);

// query-handlers.php's coercion calls from a strict_types file (a call takes its mode from the
// file it is written in).

use Utopia\Query\Builder\PostgreSQL;
use Utopia\Query\Query;

// Each type: a userland parameter of it, and an extension method's, called from this file.
return [
    'int' => [fn ($value) => (fn (int $x) => $x)($value), fn ($value) => Query::limit($value)->getValue()],
    'float' => [
        fn ($value) => (fn (float $x) => $x)($value),
        fn ($value) => (new PostgreSQL())->from('t')->tablesample($value)->build()->query,
    ],
    'bool' => [
        fn ($value) => (fn (bool $x) => $x)($value),
        fn ($value) => Query::parse('{"method":"equal","attribute":"a","values":[1]}', $value)->getAttribute(),
    ],
];
