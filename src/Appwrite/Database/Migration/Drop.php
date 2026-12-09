<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Storage;

/**
 * `_metadata` goes last, so an interrupted drop resumes from the list it still holds.
 */
final readonly class Drop
{
    /**
     * @return int the tables this run dropped, `_metadata` included
     *
     * @throws \InvalidArgumentException when $source is, or reads, a shared-tables namespace
     */
    public function run(Database $source): int
    {
        if ($source->hasSharedTables()) {
            throw new \InvalidArgumentException('Refusing to drop a shared-tables namespace: every tenant on it would lose its tables');
        }

        if (!$source->collectionExists(Database::METADATA)) {
            return 0;
        }

        $metadata = $this->metadata($source);
        $tables = \array_values(\array_diff(\array_unique(\array_map(
            static fn (Document $row): string => $row->getId(),
            $metadata,
        )), [Database::METADATA]));

        if ($this->tenanted($source, $metadata, $tables)) {
            throw new \InvalidArgumentException("Refusing to drop namespace {$source->getNamespace()}: it holds rows that carry a tenant, so it is a shared-tables namespace");
        }

        $dropped = 0;

        foreach ($tables as $table) {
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
     * Drops the physical table, or its permissions table when an interrupted drop left
     * only that. Relationship bookkeeping is skipped, since its tables go too.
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
     * @return list<Document>
     */
    private function metadata(Database $source): array
    {
        return $source->getAuthorization()->skip(static function () use ($source): array {
            $rows = [];
            foreach ($source->cursor(Database::METADATA) as $row) {
                $rows[] = $row;
            }

            return $rows;
        });
    }

    /**
     * A legacy namespace has no tenant column, so any tenant read back proves the handle
     * reaches a shared one, whose global tables hold every tenant's rows.
     *
     * @param list<Document> $metadata
     * @param list<string> $tables
     */
    private function tenanted(Database $source, array $metadata, array $tables): bool
    {
        foreach ($metadata as $row) {
            if ($row->getTenant() !== null) {
                return true;
            }
        }

        return $source->getAuthorization()->skip(static fn (): bool => $source->skipFilters(static function () use ($source, $tables): bool {
            foreach ($tables as $table) {
                if (!$source->collectionExists($table)) {
                    continue;
                }

                $first = $source->find($table, [Query::limit(1)])[0] ?? null;

                if ($first !== null && $first->getTenant() !== null) {
                    return true;
                }
            }

            return false;
        }));
    }
}
