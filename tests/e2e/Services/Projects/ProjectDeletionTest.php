<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Projects;

use Appwrite\Event\Message\Delete;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\DI\Container;

final class ProjectDeletionTest extends Scope
{
    use ProjectCustom;
    use ProjectDatabase;
    use SideServer;

    public function testDeleteProjectPreservesOtherTenantsOnRedelivery(): void
    {
        $first = $this->getProject(true);
        $second = $this->getProject(true);
        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];
        $databaseId = Id::unique();
        foreach ([$first, $second] as $project) {
            $response = $this->client->call(Client::METHOD_POST, '/databases', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $project['apiKey'],
            ], ['databaseId' => $databaseId, 'name' => 'Cleanup']);
            $this->assertSame(201, $response['headers']['status-code']);
        }

        $global = 'rollout' . Id::unique();
        [$project, $other, $owned, $shared] = $this->withFactory(function ($factory) use ($first, $second, $databaseId): array {
            $platform = $factory->platform();
            $project = $platform->getDocument('projects', $first['$id']);
            $other = $platform->getDocument('projects', $second['$id']);
            $deleted = $factory->project($project);
            $owned = 'database_' . $deleted->getDocument('databases', $databaseId)->getSequence();
            $this->assertTrue($deleted->collectionExists($owned));
            return [$project, $other, $owned, $deleted->hasSharedTables()];
        });

        try {
            if ($shared) {
                $this->withFactory(function ($factory) use ($project, $other, $global, $databaseId): void {
                    $deleted = $factory->project($project);
                    $survivor = $factory->project($other);
                    $this->assertSame($deleted->getNamespace(), $survivor->getNamespace());
                    $this->assertNotSame($deleted->getTenant(), $survivor->getTenant());

                    // A rollout can create a global collection before this worker knows its name.
                    $deleted->withTenant(null, fn () => $deleted->createCollection(Collection::create(id: $global)));
                    foreach ([$deleted, $survivor] as $database) {
                        $database->createDocument($global, new Document(['$id' => $databaseId]));
                        $this->assertSame($databaseId, $database->findOne($global)->getId());
                        $this->assertSame($global, $database->findOne(Database::METADATA, [Query::equal('$id', [$global])])->getId());
                    }
                });
            }

            $directory = APP_STORAGE_IMPORTS . '/app-' . $project->getId();
            foreach (['delete', 'redelivery'] as $attempt) {
                // Imports are removed after the database cleanup. Wait for a fresh marker on each delivery.
                $this->assertTrue(\mkdir($directory, 0755, true));
                $this->assertNotFalse(\file_put_contents($directory . '/pending.csv', $attempt));
                if ($attempt === 'delete') {
                    $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $project->getId(), $headers);
                    $this->assertSame(204, $response['headers']['status-code']);
                } else {
                    $this->withFactory(function () use ($project): void {
                        global $container;
                        $context = new Container($container);
                        $context->set('pools', fn ($register) => $register->get('pools'), ['register'])->scope('pools');
                        $publisher = $context->get('publisherForDeletes');
                        $this->assertNotFalse($publisher->enqueue(new Delete(project: $project, type: DELETE_TYPE_DOCUMENT, document: $project)));
                    });
                }

                $this->assertEventually(function () use ($directory): void {
                    \clearstatcache();
                    $this->assertDirectoryDoesNotExist($directory);
                }, 30_000, 250);

                $this->withFactory(function ($factory) use ($project, $other, $owned, $global, $databaseId, $attempt): void {
                    $deleted = $factory->project($project);
                    $survivor = $factory->project($other);
                    $this->assertFalse($deleted->collectionExists($owned), $attempt);
                    $this->assertSame($databaseId, $survivor->findOne('databases', [Query::equal('$id', [$databaseId])])->getId());
                    if (!$deleted->hasSharedTables()) {
                        $this->assertFalse($deleted->collectionExists(Database::METADATA));
                        return;
                    }

                    $this->assertTrue($deleted->findOne('databases', [Query::equal('$id', [$databaseId])])->isEmpty());
                    $this->assertTrue($deleted->findOne(Database::METADATA, [Query::equal('$id', [$owned])])->isEmpty());
                    $metadata = $survivor->findOne(Database::METADATA, [Query::equal('$id', [$global])]);
                    $this->assertSame($global, $metadata->getId(), $attempt);
                    $this->assertNull($metadata->getTenant());
                    $this->assertSame($databaseId, $survivor->findOne($global)->getId(), $attempt);
                    $this->assertTrue($deleted->findOne($global)->isEmpty(), $attempt . ' must remove only the deleted tenant rows');
                });
            }
        } finally {
            if ($shared) {
                $this->withFactory(function ($factory) use ($project, $global): void {
                    $database = $factory->project($project);
                    if (!$database->findOne(Database::METADATA, [Query::equal('$id', [$global])])->isEmpty()) {
                        $database->withTenant(null, fn () => $database->deleteCollection($global));
                    }
                });
            }
        }
    }
}
