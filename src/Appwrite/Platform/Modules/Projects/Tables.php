<?php

namespace Appwrite\Platform\Modules\Projects;

use Appwrite\Database\Provisioner;
use Utopia\Audit\Adapter\Database as AdapterDatabase;
use Utopia\Audit\Audit;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Query;

/**
 * The tables of a project that does not share them with others.
 */
trait Tables
{
    /**
     * Create the tables of a project that was just stored. If that fails, the project is removed again.
     */
    protected function createTables(Database $dbForPlatform, Provisioner $databaseFactory, Document $project): void
    {
        $dbForProject = null;
        $created = [];

        try {
            $dbForProject = $databaseFactory->provisioning($project);
            // A database that lost a commit gives the same number out again. The first create may still remove its tables.
            if ($dbForProject->collectionExists(Database::METADATA)) {
                throw new Duplicate('The tables of a new project already exist');
            }
            // Of two creates that both came this far, only one gets the metadata table. Database::create() would accept it.
            $schema = $dbForProject->getAdapter();
            $schema->create($schema->getDatabase());
            $definition = Database::collectionDefinition();
            $schema->createCollection($definition->getId(), $definition->attributes(), $definition->indexes());
            // Only a table that was not there before is removed again
            $created[] = Database::METADATA;
            $dbForProject->create();

            $adapter = new AdapterDatabase($dbForProject);
            $name = $adapter->getCollectionName();
            if (!$dbForProject->collectionExists($name)) {
                $created[] = $name;
            }
            $audit = new Audit($adapter);
            $audit->setup();

            /** @var array $collections */
            $collections = Config::getParam('collections', [])['projects'] ?? [];

            foreach ($collections as $key => $collection) {
                if (($collection['$collection'] ?? '') !== Database::METADATA) {
                    continue;
                }

                if (!$dbForProject->collectionExists($key)) {
                    $created[] = (string) $key;
                }

                $dbForProject->createCollection(Collection::create(
                    id: $key,
                    attributes: $collection['attributes'],
                    indexes: $collection['indexes'],
                ));
            }
        } catch (\Throwable $error) {
            $this->removeProject($dbForPlatform, $dbForProject, $project, $created);

            throw $error;
        }
    }

    /**
     * The project goes first: tables left behind belong to nobody, a project left behind has no tables.
     *
     * @param list<string> $created the collections to remove, in the order they were created
     */
    private function removeProject(Database $dbForPlatform, ?Database $dbForProject, Document $project, array $created): void
    {
        $remove = function () use ($dbForPlatform, $project): void {
            $stored = $dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true);

            // Another project can have the ID by now
            if ($stored->getSequence() !== $project->getSequence()) {
                return;
            }

            $dbForPlatform->deleteDocuments('projectKeys', [
                Query::equal('projectInternalId', [$project->getSequence()]),
                Query::orderAsc(),
            ]);
            $dbForPlatform->deleteDocument('projects', $project->getId());
        };

        try {
            $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->skipFilters(
                fn () => $dbForPlatform->withTransaction($remove),
                [...APP_PROJECTS_SUBQUERIES, 'encrypt'],
            ));
        } catch (\Throwable $error) {
            Console::error('Failed to remove project ' . $project->getSequence() . ' after its tables could not be created: ' . $error->getMessage());

            return;
        }

        try {
            $dbForPlatform->purgeCachedDocument('projects', $project->getId());
        } catch (\Throwable $error) {
            Console::error('Failed to purge the cache of project ' . $project->getSequence() . ': ' . $error->getMessage());
        }

        foreach (\array_reverse($created) as $collection) {
            try {
                // A create that failed halfway can leave a table without its entry in the metadata
                try {
                    $dbForProject?->getAdapter()->deleteCollection($collection);
                } catch (NotFound) {
                    // The failed create did not get to this table
                }
                // A cached definition would make a later create skip the table
                if ($collection !== Database::METADATA) {
                    $dbForProject?->purgeCachedCollection($collection);
                }
            } catch (\Throwable $error) {
                Console::error('Failed to remove table ' . $collection . ' of project ' . $project->getSequence() . ' or its cached definition, the rest stays: ' . $error->getMessage());

                // The metadata table stays too, so no later create can use this number
                return;
            }
        }
    }
}
