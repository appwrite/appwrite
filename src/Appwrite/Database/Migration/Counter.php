<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Adapter\Pool;
use Utopia\Database\Adapter\Postgres;
use Utopia\Database\Database;
use Utopia\Database\Storage;

/**
 * Moves a table's sequence counter past the highest `$sequence` it holds.
 *
 * Postgres numbers rows from a serial counter that an insert naming its own `_id`
 * leaves where it was, so after rows are copied with their sequences kept the next
 * ordinary insert would be handed one of theirs. MariaDB, MySQL and SQLite move their
 * counters on such an insert by themselves, and MongoDB has none, so on every other
 * engine this does nothing.
 */
final class Counter
{
    public static function advance(Database $database, string $collection): void
    {
        $adapter = $database->getAdapter();

        if ($adapter instanceof Pool) {
            $adapter->getPool()->use(static function (mixed $connection) use ($database, $collection): void {
                if ($connection instanceof Postgres) {
                    self::set($connection, $database->getDatabase(), $database->getNamespace(), $collection);
                }
            });

            return;
        }

        if ($adapter instanceof Postgres) {
            self::set($adapter, $database->getDatabase(), $database->getNamespace(), $collection);
        }
    }

    private static function set(Postgres $adapter, string $database, string $namespace, string $collection): void
    {
        $table = self::table($adapter, $database, $namespace, $collection);
        $column = Storage::SEQUENCE;

        $adapter->rawQuery(
            "SELECT setval(pg_get_serial_sequence(?, '{$column}'), GREATEST(COALESCE((SELECT MAX(\"{$column}\") FROM {$table}), 1), 1))",
            [$table],
        );
    }

    /**
     * The quoted name the adapter stores $collection's table under, resolved by the
     * adapter itself so a name past Postgres' identifier limit is hashed exactly as the
     * table was created.
     */
    private static function table(Postgres $adapter, string $database, string $namespace, string $collection): string
    {
        $qualify = \Closure::bind(
            static fn (Postgres $adapter): string => \implode('.', \array_map(
                $adapter->quote(...),
                \explode('.', $adapter->qualifyTable($database, $namespace, $collection), 2),
            )),
            null,
            Postgres::class,
        );

        return $qualify($adapter);
    }
}
