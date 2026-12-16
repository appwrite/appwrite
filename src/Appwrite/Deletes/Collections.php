<?php

namespace Appwrite\Deletes;

use Appwrite\Database\Factory;
use RuntimeException;
use Utopia\Console\Console;
use Utopia\Abuse\Adapter\TimeLimit\Database as AbuseDatabase;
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

    public function __construct(private string $tenant)
    {
        $this->shared = [...Factory::projectGlobalCollections(), AbuseDatabase::COLLECTION];
    }

    /**
     * Drops each collection the project owns on $database and deletes its rows from the shared ones.
     * A failure propagates, so a redelivery can finish the rest.
     */
    public function clean(Database $database): void
    {
        $tenant = $database->getTenant();

        if ($tenant === null || (string) $tenant !== $this->tenant) {
            throw new RuntimeException('Project deletion requires the project tenant');
        }

        $database->getAuthorization()->skip(function () use ($database): void {
            $dropped = [];

            foreach ($database->cursor(Database::METADATA, batchSize: 25) as $collection) {
                $id = $collection->getId();
                $owner = $collection->getTenant();
                Console::info('[collections-debug] tenant=' . $this->tenant . ' namespace=' . $database->getNamespace() . ' id=' . $id . ' owner=' . \var_export($owner, true));

                if ($id === Database::METADATA || ($owner !== null && (string) $owner !== $this->tenant)) {
                    continue;
                }

                // Global metadata can precede this worker's config during a rollout.
                if ($owner === null || \in_array($id, $this->shared, true)) {
                    $database->deleteDocuments($id, [Query::orderAsc()]);
                    continue;
                }

                $database->deleteCollection($id);
                $dropped[] = $id;
                Console::info('[collections-debug] dropped ' . $id . ' exists=' . \var_export($database->collectionExists($id), true) . ' definition=' . \var_export(!$database->getDocument(Database::METADATA, $id)->isEmpty(), true));
            }

            // An edition's deleteCollection may drop the table and keep its definition row.
            Console::info('[collections-debug] loop done tenant=' . $this->tenant . ' dropped=' . \implode(',', $dropped));
            foreach ($dropped as $id) {
                if (!$database->getDocument(Database::METADATA, $id)->isEmpty()) {
                    $database->deleteDocument(Database::METADATA, $id);
                }
            }
        });
    }
}
