<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Projects;

use Appwrite\Event\Event;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\System\System;

final class ProjectDeletionTest extends Scope
{
    use ProjectCustom;
    use ProjectDatabase;
    use SideServer;

    public function testDeleteProjectPreservesOtherTenants(): void
    {
        $first = $this->getProject(true);
        $second = $this->getProject(true);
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
        [$project, $other, $owned] = $this->withFactory(function ($factory) use ($first, $second, $databaseId): array {
            $platform = $factory->platform();
            $project = $platform->getDocument('projects', $first['$id']);
            $other = $platform->getDocument('projects', $second['$id']);
            $deleted = $factory->project($project);
            $owned = 'database_' . $deleted->getDocument('databases', $databaseId)->getSequence();
            $this->assertTrue($deleted->collectionExists($owned));
            return [$project, $other, $owned];
        });

        try {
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

            $this->deleteProject($project->getId());

            $this->assertEventually(function () use ($project, $other, $owned, $global, $databaseId): void {
                $this->withFactory(function ($factory) use ($project, $other, $owned, $global, $databaseId): void {
                    $deleted = $factory->project($project);
                    $survivor = $factory->project($other);
                    $this->assertFalse($deleted->collectionExists($owned));
                    $this->assertSame($databaseId, $survivor->findOne('databases', [Query::equal('$id', [$databaseId])])->getId());
                    $this->assertTrue($deleted->findOne('databases', [Query::equal('$id', [$databaseId])])->isEmpty());
                    $definition = $deleted->findOne(Database::METADATA, [Query::equal('$id', [$owned])]);
                    $this->assertTrue($definition->isEmpty(), 'The deleted project\'s definition survived: ' . \json_encode([
                        'id' => $definition->getId(),
                        'tenant' => $definition->getTenant(),
                        'handleTenant' => $deleted->getTenant(),
                        'survivorTenant' => $survivor->getTenant(),
                        'namespace' => $deleted->getNamespace(),
                        'tenantless' => !$deleted->withTenant(null, fn () => $deleted->findOne(Database::METADATA, [Query::equal('$id', [$owned])]))->isEmpty(),
                        'survivorSees' => !$survivor->findOne(Database::METADATA, [Query::equal('$id', [$owned])])->isEmpty(),
                    ]));
                    $metadata = $survivor->findOne(Database::METADATA, [Query::equal('$id', [$global])]);
                    $this->assertSame($global, $metadata->getId());
                    $this->assertNull($metadata->getTenant());
                    $this->assertSame($databaseId, $survivor->findOne($global)->getId());
                    $this->assertTrue($deleted->findOne($global)->isEmpty());
                });
            }, 30_000, 250);
        } finally {
            $this->withFactory(function ($factory) use ($project, $global): void {
                $database = $factory->project($project);
                if (!$database->findOne(Database::METADATA, [Query::equal('$id', [$global])])->isEmpty()) {
                    $database->withTenant(null, fn () => $database->deleteCollection($global));
                }
            });
        }
    }

    #[Group('queueRetry')]
    public function testRetryProjectDeletionAfterSecondaryFailure(): void
    {
        $victim = $this->getProject(true);
        $observer = $this->getProject(true);
        $queue = System::getEnv('_APP_DELETE_QUEUE_NAME', Event::DELETE_QUEUE_NAME);
        $failed = function () use ($observer, $queue): int {
            $response = $this->client->call(Client::METHOD_GET, "/health/queue/failed/$queue", [
                'x-appwrite-project' => $observer['$id'],
                'x-appwrite-key' => $observer['apiKey'],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            return $response['body']['size'];
        };
        $this->assertSame(0, $failed());

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $victim['$id'],
            'x-appwrite-key' => $victim['apiKey'],
        ];
        $id = Id::unique();
        $created = $this->client->call(Client::METHOD_POST, '/documentsdb', $headers, ['databaseId' => $id, 'name' => 'Retry']);
        $this->assertSame(201, $created['headers']['status-code']);
        $collection = $this->client->call(Client::METHOD_POST, "/documentsdb/$id/collections", $headers, [
            'collectionId' => Id::unique(),
            'name' => 'Records',
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);

        // Make only this project's secondary pool unavailable. Its catalog is the only way to find the table on retry.
        [$project, $database, $table] = $this->withFactory(function ($factory) use ($victim, $id, $collection): array {
            $project = $factory->platform()->getDocument('projects', $victim['$id']);
            $primary = $factory->project($project);
            $database = $primary->getDocument('databases', $id);
            $catalog = 'database_' . $database->getSequence();
            $table = $catalog . '_collection_' . $primary->getDocument($catalog, $collection['body']['$id'])->getSequence();
            $this->assertTrue($factory->tenant($database, $project)->collectionExists($table));
            $primary->updateDocument('databases', $id, new Document(['database' => 'mongodb://missing_pool']));
            return [$project, $database, $table];
        });

        $this->deleteProject($project->getId());
        $this->assertEventually(fn () => $this->assertSame(1, $failed(), 'The failed deletion must be retryable'), 15_000, 250);
        $this->withFactory(function ($factory) use ($project, $database, $table): void {
            $primary = $factory->project($project);
            $this->assertTrue($primary->collectionExists('databases'));
            $this->assertTrue($factory->tenant($database, $project)->collectionExists($table));
            $primary->updateDocument('databases', $database->getId(), new Document(['database' => $database->getAttribute('database')]));
        });

        $stdout = $stderr = '';
        $retry = (new Command('queue-retry'))->argument("--name=$queue")->argument('--limit=1');
        $this->assertSame(0, Console::execute($retry, '', $stdout, $stderr), $stderr);
        $this->assertEventually(function () use ($project, $database, $table): void {
            $this->withFactory(function ($factory) use ($project, $database, $table): void {
                $primary = $factory->project($project);
                $this->assertFalse($factory->tenant($database, $project)->collectionExists($table));
                $this->assertFalse($primary->collectionExists('database_' . $database->getSequence()));
                $this->assertTrue($primary->collectionExists(Database::METADATA));
            });
        }, 30_000, 250);
        $this->assertSame(0, $failed());
    }

    private function deleteProject(string $id): void
    {
        $response = $this->client->call(Client::METHOD_DELETE, '/projects/' . $id, [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ]);
        $this->assertSame(204, $response['headers']['status-code']);
    }
}
