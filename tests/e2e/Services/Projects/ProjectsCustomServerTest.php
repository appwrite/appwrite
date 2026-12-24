<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Projects;

use Appwrite\Event\Event;
use Appwrite\Maintenance\Cohort;
use Appwrite\Maintenance\Cycle;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Support\Projects\ProjectDatabase;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\System\System;

final class ProjectsCustomServerTest extends Scope
{
    use ProjectsBase;
    use ProjectCustom;
    use SideServer;
    use ProjectDatabase;

    // Domains

    public function testCreateProjectRule()
    {
        $testId = \uniqid();

        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-mode' => 'admin',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]);

        $response = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', $headers, [
            'domain' => $testId . '-api.appwrite.test',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', $headers, [
            'resourceType' => 'api',
            'domain' => $testId . '-abc.test.io',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        // duplicate rule
        $response2 = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', $headers, [
            'domain' => $testId . '-abc.test.io',
        ]);

        $this->assertEquals(409, $response2['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/proxy/rules/' . $response['body']['$id'], $headers);

        $this->assertEquals(204, $response['headers']['status-code']);

        $functionsDomain = \explode(',', System::getEnv('_APP_DOMAIN_FUNCTIONS', ''))[0];

        $response = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', $headers, [
            'domain' => $functionsDomain,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);


        $sitesDomain = \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0];

        $response = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', $headers, [
            'domain' => $sitesDomain,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // prevent functions domain
        $response = $this->client->call(Client::METHOD_POST, '/proxy/rules/function', $headers, [
            'domain' => $functionsDomain,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // prevent sites domain
        $response = $this->client->call(Client::METHOD_POST, '/proxy/rules/site', $headers, [
            'domain' => $sitesDomain,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $deniedDomains = [
            'sites.localhost',
            'functions.localhost',
            'appwrite.test',
            'localhost'
        ];

        foreach ($deniedDomains as $deniedDomain) {
            $response = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', $headers, [
                'domain' => $deniedDomain,
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
        }
    }

    public function testCreateProjectCreatesItsFirstKey(): void
    {
        // Test for SUCCESS: POST /v1/projects writes the project with key version 1 and that key
        $project = $this->getProject(true);

        [$version, $keys] = $this->withFactory(function ($factory) use ($project): array {
            $platform = $factory->platform();
            $stored = $platform->getDocument('projects', $project['$id']);

            return [
                $stored->getAttribute('encryptionKeyVersion'),
                $platform->find('projectKeys', [Query::equal('projectInternalId', [$stored->getSequence()])]),
            ];
        });

        $this->assertSame(1, $version);
        $this->assertCount(1, $keys);
        $this->assertSame(1, $keys[0]->getAttribute('version'));
        $this->assertSame($project['$id'], $keys[0]->getAttribute('projectId'));
        $this->assertSame('active', $keys[0]->getAttribute('status'));
    }

    public function testBootCreatesNoConsoleKey(): void
    {
        // CI runs this on the started stack before it migrates: the server's start wrote no console key
        if (System::getEnv('_APP_E2E_FRESH_INSTANCE', 'disabled') !== 'enabled') {
            $this->markTestSkipped('Requires a started instance that no migration has run on.');
        }
        // No console write: once the release encrypts with project keys, the console cannot write before it has its key
        $key = $this->withFactory(fn ($factory) => $factory->platform()->getDocument('projectKeys', 'console-1'));

        $this->assertTrue($key->isEmpty(), 'The server created the console key at boot');
    }

    public function testMigrationGivesTheConsoleItsFirstKey(): void
    {
        // CI runs the migration once the stack is up, as an upgrade does
        $this->getProject(true);

        $key = $this->withFactory(fn ($factory) => $factory->platform()->getDocument('projectKeys', 'console-1'));

        $this->assertFalse($key->isEmpty(), 'The console has no key version 1 after the migration');
        $this->assertSame(1, $key->getAttribute('version'));
        $this->assertSame('console', $key->getAttribute('projectId'));
        $this->assertSame('active', $key->getAttribute('status'));
    }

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

            $this->deleteProject($project->getId());

            $this->assertEventually(function () use ($project, $other, $owned, $global, $databaseId): void {
                $this->withFactory(function ($factory) use ($project, $other, $owned, $global, $databaseId): void {
                    $deleted = $factory->project($project);
                    $survivor = $factory->project($other);
                    $this->assertFalse($deleted->collectionExists($owned));
                    $this->assertSame($databaseId, $survivor->findOne('databases', [Query::equal('$id', [$databaseId])])->getId());
                    if (!$deleted->hasSharedTables()) {
                        $this->assertFalse($deleted->collectionExists(Database::METADATA));
                        return;
                    }

                    $this->assertTrue($deleted->findOne('databases', [Query::equal('$id', [$databaseId])])->isEmpty());
                    $this->assertTrue($deleted->findOne(Database::METADATA, [Query::equal('$id', [$owned])])->isEmpty());
                    $metadata = $survivor->findOne(Database::METADATA, [Query::equal('$id', [$global])]);
                    $this->assertSame($global, $metadata->getId());
                    $this->assertNull($metadata->getTenant());
                    $this->assertSame($databaseId, $survivor->findOne($global)->getId());
                    $this->assertTrue($deleted->findOne($global)->isEmpty());
                });
            }, 30_000, 250);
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
                $this->assertSame($primary->hasSharedTables(), $primary->collectionExists(Database::METADATA));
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

    private const string SCHEDULER = 'appwrite-task-scheduler';

    private const string RUST_SCHEDULER = 'appwrite-task-schedule-maintenance';

    private const string WORKER = 'appwrite-worker';

    private const int TIMEOUT = 300;

    /**
     * @var array<string, string> each container's restart count when the test first asked for it
     */
    private array $restarts = [];

    public function testActiveProjectGetsMaintenance(): void
    {
        $this->assertMaintained(Cohort::Active);
    }

    public function testInactiveProjectGetsMaintenance(): void
    {
        $this->assertMaintained(Cohort::Inactive);
    }

    /**
     * CI starts the Rust scheduler beside the PHP one before this test.
     */
    #[Group('maintenanceStandby')]
    public function testInactiveMaintenanceStandsBy(): void
    {
        $scheduler = $this->containerHostname(self::SCHEDULER);
        $this->containerHostname(self::RUST_SCHEDULER);
        $covered = $this->maintenanceClaim()['coveredUntil'];

        // Longer than the lease, so the claim is one the PHP scheduler renewed with the Rust one running.
        $until = \time() + Cycle::LEASE + 10;
        while (\time() < $until) {
            $this->assertStringStartsWith($scheduler . ':', $this->maintenanceClaim()['token'], 'the PHP scheduler keeps the claim');
            \sleep(1);
        }

        $this->assertGreaterThan($covered, $this->maintenanceClaim()['coveredUntil']);
        $this->containerHostname(self::SCHEDULER);
        $this->containerHostname(self::RUST_SCHEDULER);
    }

    /**
     * CI recreates the PHP scheduler with _APP_MAINTENANCE_INACTIVE_LOOP=disabled before this test, then runs
     * the cohort tests again, whose inactive projects only the Rust scheduler reaches.
     */
    #[Group('maintenanceTakeover')]
    public function testInactiveMaintenanceTakeover(): void
    {
        $this->assertSame('disabled', $this->containerEnvironment(self::SCHEDULER)['_APP_MAINTENANCE_INACTIVE_LOOP'] ?? null);
        $this->containerHostname(self::SCHEDULER);
        $rust = $this->containerHostname(self::RUST_SCHEDULER);
        $covered = $this->maintenanceClaim()['coveredUntil'];

        // The PHP scheduler was killed holding the claim, so the Rust one waits out the lease.
        $this->assertEventually(function () use ($rust, $covered): void {
            $claim = $this->maintenanceClaim();
            $this->assertStringStartsWith($rust . ':', $claim['token'], 'the Rust scheduler holds the claim');
            $this->assertGreaterThan($covered, $claim['coveredUntil'], 'and goes on from the stored watermark');
        }, (Cycle::LEASE + 60) * 1_000, 1_000);
        $this->containerHostname(self::SCHEDULER);
        $this->containerHostname(self::RUST_SCHEDULER);
    }

    /**
     * @return array{token: string, coveredUntil: float} the inactive cohort's claim, which both schedulers share
     */
    private function maintenanceClaim(): array
    {
        $redis = $this->redis();

        try {
            $claim = $redis->hGetAll('schedule-maintenance-default');
        } finally {
            $redis->close();
        }

        return ['token' => (string) ($claim['token'] ?? ''), 'coveredUntil' => (float) ($claim['coveredUntil'] ?? 0)];
    }

    /**
     * The hostname a scheduler's claim token starts with, of a container that is up and has not restarted since
     * the test first asked. A restart before the test, while the database was starting, is not the test's matter.
     */
    private function containerHostname(string $container): string
    {
        $stdout = '';
        $stderr = '';
        $command = (new Command('docker'))
            ->argument('inspect')
            ->argument('--format')
            ->argument('{{.State.Running}} {{.RestartCount}} {{.Config.Hostname}}')
            ->argument($container);

        $this->assertSame(0, Console::execute($command, '', $stdout, $stderr), $stderr);
        [$running, $restarts, $hostname] = \explode(' ', \trim($stdout));
        $this->restarts[$container] ??= $restarts;
        $this->assertSame(['true', $this->restarts[$container]], [$running, $restarts], $container . ' runs without restarting');

        return $hostname;
    }

    private function assertMaintained(Cohort $cohort): void
    {
        [$variable, $default] = match ($cohort) {
            Cohort::Active => ['_APP_MAINTENANCE_INTERVAL', '86400'],
            Cohort::Inactive => ['_APP_MAINTENANCE_INACTIVE_INTERVAL', '604800'],
        };

        $scheduler = $this->containerEnvironment(self::SCHEDULER);
        if ($scheduler === null) {
            $this->requireContainer('The ' . self::SCHEDULER . ' container is not running, so nothing schedules project maintenance');
        }

        $worker = $this->containerEnvironment(self::WORKER);
        if ($worker === null) {
            $this->requireContainer('The ' . self::WORKER . ' container is not running, so nothing consumes the maintenance queue');
        }
        $queue = match ($cohort) {
            Cohort::Active => ($worker['_APP_DELETE_QUEUE_NAME'] ?? '') ?: Event::DELETE_QUEUE_NAME,
            Cohort::Inactive => ($worker['_APP_MAINTENANCE_QUEUE_NAME'] ?? '') ?: Event::MAINTENANCE_QUEUE_NAME,
        };

        $interval = (int) (($scheduler[$variable] ?? '') ?: $default);
        if ($interval > self::TIMEOUT) {
            $this->markTestSkipped($variable . ' is ' . $interval . ' seconds, longer than the ' . self::TIMEOUT . ' seconds this test waits for the scheduler to reach a project');
        }

        // For the inactive cohort, keep the presence unexpired past one active snapshot after backdating accessedAt so
        // the active scheduler evicts the newly created project before the row becomes eligible for deletion.
        $activeInterval = (int) (($scheduler['_APP_MAINTENANCE_INTERVAL'] ?? '') ?: '86400');
        $evictionWait = $cohort === Cohort::Inactive && $activeInterval <= self::TIMEOUT ? $activeInterval : 0;
        $settleSeconds = $cohort === Cohort::Inactive ? 4 : 0;

        $project = $this->getProject(true);
        $settleUntil = \time() + $settleSeconds;
        [$presenceId, $expiresAt] = $this->createExpiringPresence($project['$id'], $cohort === Cohort::Inactive ? $settleSeconds + $evictionWait + 2 : 2);

        // The calls above stamp accessedAt as they finish, so let that settle before overwriting it. The row still
        // expires after the project is placed in its cohort (and evicted from the active scheduler), so no other
        // cohort can reach it first. From here on any API call to an inactive project would refresh accessedAt and
        // move it back to the active projects.
        while ($cohort === Cohort::Inactive && \time() < $settleUntil) {
            \usleep(100_000);
        }
        $accessedAt = match ($cohort) {
            Cohort::Active => DateTime::now(),
            Cohort::Inactive => DateTime::addSeconds(new \DateTime(), -60 * 86400),
        };
        $this->withFactory(function ($factory) use ($project, $accessedAt): void {
            $factory->platform()->updateDocument('projects', $project['$id'], new Document([
                'accessedAt' => $accessedAt,
            ]));
        });

        $processed = $this->countProcessedJobs($queue);

        while (\time() <= $expiresAt) {
            \usleep(100_000);
        }

        $this->assertEventually(function () use ($project, $presenceId, $cohort, $queue, $processed): void {
            $this->assertSame(0, $this->countPresenceRows($project['$id'], $presenceId), 'the scheduler maintained the ' . $cohort->value . ' project and deleted its expired presence');
            // The job deletes the presence before the broker counts it as committed.
            $this->assertGreaterThan($processed, $this->countProcessedJobs($queue), 'a worker committed at least one job from the ' . $queue . ' queue while the test waited');
        }, self::TIMEOUT * 1_000, 1_000);

        $stored = '';
        $this->withFactory(function ($factory) use ($project, &$stored): void {
            $stored = (string) $factory->platform()->getDocument('projects', $project['$id'])->getAttribute('accessedAt', '');
        });
        $cutoff = \time() - 30 * 86400;
        $stamp = (new \DateTime($stored))->getTimestamp();
        if ($cohort === Cohort::Active) {
            $this->assertGreaterThanOrEqual($cutoff, $stamp, 'the project stayed active for the whole wait');
        } else {
            $this->assertLessThan($cutoff, $stamp, 'the project stayed inactive for the whole wait');
        }
    }

    private function requireContainer(string $message): never
    {
        if (\getenv('CI') !== false) {
            $this->fail($message);
        }
        $this->markTestSkipped($message);
    }

    private function redis(): \Redis
    {
        $redis = new \Redis();
        $redis->connect(System::getEnv('_APP_REDIS_HOST', 'redis'), (int) System::getEnv('_APP_REDIS_PORT', '6379'));
        $password = System::getEnv('_APP_REDIS_PASS', '');
        if ($password !== '') {
            $user = System::getEnv('_APP_REDIS_USER', '');
            $redis->auth($user !== '' ? [$user, $password] : $password);
        }

        return $redis;
    }

    /**
     * The broker's count of jobs the queue's consumers committed, which only a worker settling a job moves.
     */
    private function countProcessedJobs(string $queue): int
    {
        $redis = $this->redis();

        try {
            return (int) $redis->get('utopia-queue.stats.' . $queue . '.success');
        } finally {
            $redis->close();
        }
    }

    /**
     * @return array{string, int} the presence's id and its expiry as a unix timestamp
     */
    private function createExpiringPresence(string $projectId, int $seconds): array
    {
        $key = $this->client->call(Client::METHOD_POST, '/projects/' . $projectId . '/keys', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'keyId' => Id::unique(),
            'name' => 'Project maintenance',
            'scopes' => ['users.read', 'users.write', 'presences.read', 'presences.write'],
        ]);
        $this->assertSame(201, $key['headers']['status-code']);

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $key['body']['secret'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => Id::unique() . '@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        // Stamped immediately before the call: the API refuses an expiry already in the past.
        $expiresAt = DateTime::addSeconds(new \DateTime(), $seconds);
        $presence = $this->client->call(Client::METHOD_PUT, '/presences/' . Id::unique(), $headers, [
            'userId' => $user['body']['$id'],
            'status' => 'online',
            'expiresAt' => $expiresAt,
        ]);
        $this->assertSame(200, $presence['headers']['status-code']);

        return [$presence['body']['$id'], (new \DateTime($expiresAt))->getTimestamp()];
    }

    /**
     * @return array<string, string>|null the container's environment, or null when it is not running
     */
    private function containerEnvironment(string $container): ?array
    {
        $stdout = '';
        $stderr = '';
        $command = (new Command('docker'))
            ->argument('inspect')
            ->argument('--format')
            ->argument('{{json .Config.Env}}')
            ->argument($container);

        if (Console::execute($command, '', $stdout, $stderr) !== 0) {
            return null;
        }

        $environment = [];
        foreach (\json_decode($stdout, true, flags: JSON_THROW_ON_ERROR) as $variable) {
            [$name, $value] = \explode('=', $variable, 2) + [1 => ''];
            $environment[$name] = $value;
        }

        return $environment;
    }

    private function countPresenceRows(string $projectId, string $presenceId): int
    {
        $count = -1;
        $this->withFactory(function ($factory) use ($projectId, $presenceId, &$count): void {
            $project = $factory->platform()->getDocument('projects', $projectId);
            $count = \count($factory->project($project)->find('presenceLogs', [Query::equal('$id', [$presenceId])]));
        });

        return $count;
    }
}
