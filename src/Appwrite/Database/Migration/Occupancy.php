<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

/**
 * A still-dedicated project's databases already served from a shared namespace are named
 * after sequences the shared `databases` table never handed out, so a name the move derives
 * can already belong to a live table, and a physical table there is shared by every tenant
 * whose `_metadata` names it.
 */
final readonly class Occupancy
{
    /**
     * @param Verbatim $tenant the project's handle on the namespace
     * @param Database $raw the same namespace read past its tenant filter
     * @param list<string> $live the name prefixes of the project's databases already served from the namespace
     */
    public function __construct(
        private Verbatim $tenant,
        private Database $raw,
        private array $live,
    ) {
    }

    /**
     * @param list<string> $prefixes
     */
    public static function covers(array $prefixes, string $table): bool
    {
        foreach ($prefixes as $prefix) {
            if (\str_starts_with($table, $prefix)) {
                return true;
            }
        }

        return false;
    }

    public function live(string $table): bool
    {
        return self::covers($this->live, $table);
    }

    /**
     * @param list<string> $tables the names a write is about to create
     * @return list<string>
     */
    public function conflicts(array $tables): array
    {
        $conflicts = [];

        foreach (\array_unique($tables) as $table) {
            if ($this->live($table)) {
                $conflicts[] = "{$table}: a live database of this project on the shared tables already uses this name";
            } elseif ($this->taken($table)) {
                $conflicts[] = "{$table}: already exists on the shared tables, so the move cannot write it";
            }
        }

        return $conflicts;
    }

    /**
     * @return list<string> the tables whose `_metadata` row the project owns
     */
    public function owned(): array
    {
        $tenant = (string) $this->tenant->getTenant();

        return $this->tenant->getAuthorization()->skip(function () use ($tenant): array {
            $tables = [];

            foreach ($this->tenant->cursor(Database::METADATA) as $metadata) {
                if ($metadata->getTenant() !== null && (string) $metadata->getTenant() === $tenant) {
                    $tables[] = $metadata->getId();
                }
            }

            return $tables;
        });
    }

    /**
     * Removes the project's copy of a table it owns and no live database uses. The physical
     * table goes only when no other tenant's `_metadata` names it.
     */
    public function release(string $table): void
    {
        if ($this->live($table) || !$this->owns($table)) {
            return;
        }

        $shared = $this->holders($table) > 1;

        $this->tenant->getAuthorization()->skip(function () use ($table, $shared): void {
            if ($shared) {
                $this->tenant->deleteDocuments($table);
            } else {
                Drop::table($this->tenant, $table);
            }

            $this->tenant->deleteDocument(Database::METADATA, $table);
            $this->tenant->purgeCachedCollection($table);
        });
    }

    private function taken(string $table): bool
    {
        return $this->tenant->collectionExists($table)
            || $this->tenant->getAuthorization()->skip(fn (): bool => $this->tenant->findCollection($table) !== null);
    }

    private function owns(string $table): bool
    {
        $owner = $this->tenant->getAuthorization()->skip(fn (): ?Collection => $this->tenant->findCollection($table))?->getTenant();

        return $owner !== null && (string) $owner === (string) $this->tenant->getTenant();
    }

    private function holders(string $table): int
    {
        return \count($this->raw->getAuthorization()->skip(fn (): array => $this->raw->find(Database::METADATA, [
            Query::equal(Document::ID, [$table]),
            Query::limit(2),
        ])));
    }
}
