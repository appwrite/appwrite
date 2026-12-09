<?php

namespace Appwrite\Deletes;

use Appwrite\Database\Factory;
use Throwable;
use Utopia\Abuse\Adapter\TimeLimit\Database as AbuseDatabase;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Query;

/**
 * A deleted project's collections on the shared tables. A collection every tenant shares
 * keeps its table and its tenantless `_metadata` row and loses only the project's rows;
 * dropping it, or deleting that row, would break it for every other project.
 */
final readonly class Collections
{
    /**
     * @var list<string>
     */
    private array $shared;

    public function __construct()
    {
        $this->shared = [...Factory::projectGlobalCollections(), AbuseDatabase::COLLECTION];
    }

    /**
     * Drops each collection the project owns on $database and deletes its rows from the shared ones.
     */
    public function clean(Database $database): void
    {
        foreach ($database->cursor(Database::METADATA, batchSize: 25) as $collection) {
            $id = $collection->getId();

            try {
                if (\in_array($id, $this->shared, true)) {
                    $database->deleteDocuments($id, [Query::orderAsc()]);
                    continue;
                }

                $database->deleteCollection($id);
            } catch (Throwable $error) {
                Console::error("Failed to delete collection {$id}: {$error->getMessage()}");
            }
        }
    }

    /**
     * Deletes the `_metadata` rows the project still holds on $database.
     *
     * @return int the rows deleted
     */
    public function forget(Database $database): int
    {
        $queries = [
            ...\array_map(static fn (string $id): Query => Query::notEqual('$id', $id), $this->shared),
            Query::orderAsc(),
        ];

        // Cursor validation rejects the underscores collection ids carry.
        return $database->skipValidation(static fn (): int => $database->deleteDocuments(Database::METADATA, $queries));
    }
}
