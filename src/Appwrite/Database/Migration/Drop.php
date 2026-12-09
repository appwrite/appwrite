<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;
use Utopia\Database\Storage;

/**
 * Drops a project's legacy dedicated `_{sequence}` namespace once its data lives on the
 * shared tables: every table its `_metadata` lists, then `_metadata` itself, which goes
 * last so an interrupted drop resumes from the list it still holds.
 */
final readonly class Drop
{
    /**
     * @return int the tables this run dropped, `_metadata` included
     *
     * @throws \InvalidArgumentException when $source is a shared-tables handle
     */
    public function run(Database $source): int
    {
        if ($source->hasSharedTables()) {
            throw new \InvalidArgumentException('Refusing to drop a shared-tables namespace: every tenant on it would lose its tables');
        }

        if (!$source->collectionExists(Database::METADATA)) {
            return 0;
        }

        $dropped = 0;

        foreach ($this->tables($source) as $table) {
            if (self::table($source, $table)) {
                $dropped++;
            }
            $source->purgeCachedCollection($table);
        }

        if (self::table($source, Database::METADATA)) {
            $dropped++;
        }
        $source->purgeCachedCollection(Database::METADATA);

        return $dropped;
    }

    /**
     * Drops the physical table and its permissions table, whichever of them is still
     * there: an interrupted drop can leave a `_metadata` row without its table, or a
     * permissions table without its main table. Relationship bookkeeping is skipped,
     * since the tables it would update are dropped too.
     *
     * @return bool whether the main table existed and was dropped
     */
    public static function table(Database $database, string $table): bool
    {
        $adapter = $database->getAdapter();

        if ($database->collectionExists($table)) {
            $adapter->deleteCollection($table);

            return true;
        }

        $permissions = Storage::permissionsTable($table);
        if ($database->collectionExists($permissions)) {
            $adapter->deleteCollection($permissions);
        }

        return false;
    }

    /**
     * @return list<string>
     */
    private function tables(Database $source): array
    {
        $tables = $source->getAuthorization()->skip(static function () use ($source): array {
            $tables = [];
            foreach ($source->cursor(Database::METADATA) as $metadata) {
                $tables[] = $metadata->getId();
            }

            return $tables;
        });

        return \array_values(\array_diff(\array_unique($tables), [Database::METADATA]));
    }
}
