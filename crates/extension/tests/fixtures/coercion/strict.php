<?php

declare(strict_types=1);

// query-handlers.php's coercion calls from a strict_types file (a call takes its mode from the
// file it is written in).

use Utopia\Query\Builder\PostgreSQL;
use Utopia\Query\Query;

// Each type: what an extension method takes when given the value, and what it takes when given what a
// userland parameter of the type converts the value to, both called from this file.
return [
    'int' => [
        fn ($value) => Query::limit((fn (int $x) => $x)($value))->getValue(),
        fn ($value) => Query::limit($value)->getValue(),
    ],
    'float' => [
        fn ($value) => (new PostgreSQL())->from('t')->tablesample((fn (float $x) => $x)($value))->build()->query,
        fn ($value) => (new PostgreSQL())->from('t')->tablesample($value)->build()->query,
    ],
    'bool' => [
        function ($value) {
            $query = Query::equal('a', [1]);
            $query->setOnArray((fn (bool $x) => $x)($value));

            return $query->onArray();
        },
        function ($value) {
            $query = Query::equal('a', [1]);
            $query->setOnArray($value);

            return $query->onArray();
        },
    ],
];
