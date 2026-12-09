<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Removes everything an earlier, unfinished move of one project wrote to the shared
 * tables, so the move restarts from nothing: the tables its tenant owns, then its rows in
 * every system collection. Runs on the project's tenant handle, which reaches no other
 * tenant's rows.
 */
final readonly class Purge
{
    /**
     * Tables before the junctions between them, and each database's definitions table
     * after its tables.
     */
    private const array ORDER = [
        CollectionKind::Collection,
        CollectionKind::Junction,
        CollectionKind::Database,
        CollectionKind::Bucket,
    ];

    /**
     * @param array<string> $system the project's system collection ids
     */
    public function __construct(private array $system)
    {
    }

    /**
     * @param list<string> $live the name prefixes of the tenant's databases already served from these tables, which stay
     *
     * @throws \InvalidArgumentException when $destination is not $tenant's shared-tables handle
     */
    public function run(Database $destination, string $tenant, array $live = []): void
    {
        if (!$destination->hasSharedTables() || (string) $destination->getTenant() !== $tenant) {
            throw new \InvalidArgumentException("Purging tenant {$tenant} needs that tenant's shared-tables handle");
        }

        $destination->getAuthorization()->skip(function () use ($destination, $tenant, $live): void {
            foreach ($this->tables($destination, $tenant, $live) as $table) {
                Drop::table($destination, $table);
                $destination->deleteDocument(Database::METADATA, $table);
                $destination->purgeCachedCollection($table);
            }

            foreach ($this->collections($destination) as $collection) {
                $destination->deleteDocuments($collection);
            }
        });
    }

    /**
     * The tables whose `_metadata` row the tenant owns, in drop order. The rows are the
     * record, not the tenant's `databases` and `buckets` rows: a move interrupted between
     * creating a table and writing the row that names it leaves the table all the same.
     * A tenant handle also reads the tenantless rows of the global collections, which are
     * never the tenant's to drop.
     *
     * @param list<string> $live
     * @return list<string>
     */
    private function tables(Database $destination, string $tenant, array $live): array
    {
        $ordered = [];

        foreach ($destination->cursor(Database::METADATA) as $metadata) {
            if (!$this->owns($metadata, $tenant) || Occupancy::covers($live, $metadata->getId())) {
                continue;
            }

            $position = \array_search(CollectionKind::of($metadata->getId(), $this->system), self::ORDER, true);
            if ($position !== false) {
                $ordered[$position][] = $metadata->getId();
            }
        }

        \ksort($ordered);

        return \array_merge([], ...$ordered);
    }

    private function owns(Document $metadata, string $tenant): bool
    {
        $owner = $metadata->getTenant();

        return $owner !== null && (string) $owner === $tenant;
    }

    /**
     * The system collections the shared namespace holds. `_metadata` is never one: its
     * tenant handle also reaches the global rows.
     *
     * @return list<string>
     */
    private function collections(Database $destination): array
    {
        return \array_values(\array_filter(
            \array_unique($this->system),
            static fn (string $collection): bool => $collection !== Database::METADATA
                && $destination->findCollection($collection) !== null,
        ));
    }
}
