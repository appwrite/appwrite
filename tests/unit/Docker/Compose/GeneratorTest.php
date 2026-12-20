<?php

declare(strict_types=1);

namespace Tests\Unit\Docker\Compose;

use Appwrite\Docker\Compose\Generator;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class GeneratorTest extends TestCase
{
    private Generator $generator;

    public function setUp(): void
    {
        $compose = \file_get_contents(__DIR__ . '/../../../../docker-compose.yml');

        $this->assertIsString($compose);

        $this->generator = new Generator($compose);
    }

    public function testSelectsDatabaseService(): void
    {
        $compose = $this->render([
            'database' => 'mariadb',
        ]);

        $this->assertArrayHasKey('mariadb', $compose['services']);
        $this->assertArrayNotHasKey('mongodb', $compose['services']);
        $this->assertArrayNotHasKey('postgresql', $compose['services']);
        $this->assertArrayHasKey('appwrite-mariadb', $compose['volumes']);
        $this->assertArrayNotHasKey('appwrite-mongodb', $compose['volumes']);
        $this->assertArrayNotHasKey('appwrite-postgresql', $compose['volumes']);
        $this->assertArrayHasKey('appwrite-rust', $compose['services']);

        $compose = $this->render([
            'database' => 'mongodb',
        ]);

        $this->assertArrayHasKey('mongodb', $compose['services']);
        // The Rust API runs on MongoDB installations too, on the same module-prefix routing.
        $this->assertArrayHasKey('appwrite-rust', $compose['services']);
        $this->assertArrayHasKey('mongodb', $compose['services']['appwrite-rust']['depends_on']);
        // Only the modules the MongoDB lane tests run on Rust; PHP serves the rest.
        $this->assertContains(
            '_APP_RUST_ROUTES_DISABLED=${_APP_RUST_ROUTES_DISABLED:-account,teams,databases,messaging,functions,sites}',
            $compose['services']['appwrite-rust']['environment'],
        );
    }

    public function testDefaultsToPostgreSQL(): void
    {
        $compose = $this->render();

        $this->assertArrayHasKey('postgresql', $compose['services']);
        $this->assertArrayNotHasKey('mongodb', $compose['services']);
        $this->assertArrayNotHasKey('mariadb', $compose['services']);
        $this->assertArrayHasKey('appwrite-postgresql', $compose['volumes']);
        $this->assertArrayNotHasKey('appwrite-mongodb', $compose['volumes']);
        $this->assertArrayNotHasKey('appwrite-mariadb', $compose['volumes']);
        $this->assertArrayHasKey('appwrite-rust', $compose['services']);
        // Every routed module runs on Rust where every lane covers it.
        $this->assertContains('_APP_RUST_ROUTES_DISABLED', $compose['services']['appwrite-rust']['environment']);
    }

    public function testKeepsProductionWorkers(): void
    {
        $compose = $this->render();

        $this->assertArrayHasKey('appwrite-worker', $compose['services']);
        $this->assertArrayHasKey('appwrite-task-scheduler', $compose['services']);
        $this->assertArrayHasKey('appwrite-task-interval', $compose['services']);
        $this->assertArrayHasKey('appwrite-embedding', $compose['services']);
        $this->assertArrayHasKey('appwrite-autogravity', $compose['services']);
        $this->assertArrayNotHasKey('profiles', $compose['services']['appwrite-worker']);
        $this->assertArrayNotHasKey('profiles', $compose['services']['appwrite-task-scheduler']);
    }

    public function testSelectsSeparateTopology(): void
    {
        $compose = $this->render([
            'topology' => 'separate',
        ]);

        $this->assertSame(['combined'], $compose['services']['appwrite-worker']['profiles']);
        $this->assertSame(['combined'], $compose['services']['appwrite-task-scheduler']['profiles']);
        $this->assertArrayHasKey('appwrite-worker-screenshots', $compose['services']);
        $this->assertArrayHasKey('appwrite-worker-executions', $compose['services']);
        $this->assertArrayHasKey('appwrite-worker-functions', $compose['services']);
        $this->assertArrayHasKey('appwrite-task-scheduler-functions', $compose['services']);
        $this->assertArrayNotHasKey('profiles', $compose['services']['appwrite-worker-functions']);
        $this->assertArrayNotHasKey('profiles', $compose['services']['appwrite-task-scheduler-functions']);

        foreach (['appwrite-worker-stats-usage', 'appwrite-worker-stats-resources', 'appwrite-task-stats-resources'] as $name) {
            $this->assertArrayHasKey($name, $compose['services']);
            $this->assertArrayNotHasKey('extends', $compose['services'][$name]);
            $this->assertArrayNotHasKey('profiles', $compose['services'][$name]);
        }
    }

    public function testSeparateTopologyMergesExtendedEnvironmentByName(): void
    {
        $compose = $this->render([
            'topology' => 'separate',
        ]);

        $combined = $compose['services']['appwrite-worker']['environment'];
        $environment = $compose['services']['appwrite-worker-distribution-builds']['environment'];

        $this->assertContains('_APP_WORKER_MAX_COROUTINES=8', $environment);
        $this->assertCount(1, \array_filter($environment, fn (string $entry): bool => \str_starts_with($entry, '_APP_WORKER_MAX_COROUTINES=')));
        $this->assertCount(\count($combined), $environment);
        $this->assertSame($combined[0], $environment[0]);
        $this->assertContains('_APP_MEMORY_LIMIT', $environment);
    }

    public function testLeavesOutReviewsByDefault(): void
    {
        $compose = $this->render();

        $this->assertArrayNotHasKey('appwrite-reviews', $compose['services']);
    }

    public function testAddsReviewsWhenEnabled(): void
    {
        $compose = $this->render([
            'reviews' => true,
        ]);

        $this->assertArrayHasKey('appwrite-reviews', $compose['services']);
        $this->assertArrayNotHasKey('profiles', $compose['services']['appwrite-reviews']);
        $this->assertContains('HANSI_AI_SECRET=${_APP_REVIEWS_AI_KEY}', $compose['services']['appwrite-reviews']['environment']);
        $this->assertContains('HANSI_AI_BASE_URL=${_APP_REVIEWS_AI_BASE_URL}', $compose['services']['appwrite-reviews']['environment']);
        $this->assertContains('host.docker.internal:host-gateway', $compose['services']['appwrite-reviews']['extra_hosts']);
    }

    public function testKeepsMongoInitFiles(): void
    {
        $compose = $this->render([
            'database' => 'mongodb',
        ]);

        $this->assertContains('./mongo-init.js:/mongo-init.js:ro', $compose['services']['mongodb']['volumes']);
        $this->assertContains('./mongo-entrypoint.sh:/mongo-entrypoint.sh:ro', $compose['services']['mongodb']['volumes']);
    }

    public function testAddsLocalHostPathMount(): void
    {
        $compose = $this->render([
            'version' => 'local',
            'hostPath' => '/tmp/appwrite',
        ]);

        $this->assertSame('/tmp/appwrite:/usr/src/code:rw', $compose['services']['appwrite']['volumes'][0]);
    }

    public function testRewritesLocalRelativeBindMountsToHostPath(): void
    {
        $compose = $this->render([
            'version' => 'local',
            'hostPath' => '/tmp/appwrite',
            'database' => 'mongodb',
        ]);

        $this->assertContains('/tmp/appwrite/mongo-init.js:/mongo-init.js:ro', $compose['services']['mongodb']['volumes']);
        $this->assertContains('/tmp/appwrite/mongo-entrypoint.sh:/mongo-entrypoint.sh:ro', $compose['services']['mongodb']['volumes']);
        $this->assertNotContains('./mongo-init.js:/mongo-init.js:ro', $compose['services']['mongodb']['volumes']);
        $this->assertNotContains('./mongo-entrypoint.sh:/mongo-entrypoint.sh:ro', $compose['services']['mongodb']['volumes']);
    }

    public function testLeavesNoRelativeBindMountOnPublishedVersions(): void
    {
        $compose = $this->render([
            'hostPath' => '/tmp/appwrite',
            'database' => 'mongodb',
        ]);

        foreach ($compose['services'] as $name => $service) {
            foreach ($service['volumes'] ?? [] as $volume) {
                if (!\is_string($volume)) {
                    continue;
                }

                $this->assertStringStartsNotWith('./', $volume, "{$name} mounts {$volume}, which resolves against wherever the generated file is run rather than the installation");
            }
        }
    }

    public function testDoesNotAddDatabaseDependencyWithoutPlaceholder(): void
    {
        $compose = $this->render([
            'database' => 'postgresql',
        ]);

        $this->assertSame(['appwrite'], $compose['services']['traefik']['depends_on']);
        $this->assertArrayHasKey('postgresql', $compose['services']['appwrite']['depends_on']);
        $this->assertArrayNotHasKey('${_APP_DB_HOST:-postgresql}', $compose['services']['appwrite']['depends_on']);
    }

    public function testKeepsLongCommandsReadable(): void
    {
        $mariadb = $this->render([
            'database' => 'mariadb',
        ]);
        $postgresql = $this->render([
            'database' => 'postgresql',
        ]);

        $this->assertSame(['mysqld', '--innodb-flush-method=fsync'], $mariadb['services']['mariadb']['command']);
        $this->assertSame(['postgres', '-c', 'max_connections=${_APP_DB_MAX_CONNECTIONS:-500}'], $postgresql['services']['postgresql']['command']);
        $this->assertSame([
            'redis-server',
            '--maxmemory',
            '512mb',
            '--maxmemory-policy',
            'allkeys-lru',
            '--maxmemory-samples',
            '5',
        ], $postgresql['services']['redis']['command']);
    }

    public function testOrchestratorRequiresTheJobsSecret(): void
    {
        $orchestrator = $this->render()['services']['orchestrator'];

        $this->assertContains('API_KEY=${_APP_JOBS_SECRET}', $orchestrator['environment'], 'The orchestrator must authenticate callers with the jobs secret');

        $image = \explode('@', $orchestrator['image'])[0];
        $separator = \strrpos($image, ':');

        $this->assertNotFalse($separator, 'The orchestrator image has no tag');

        $tag = \substr($image, $separator + 1);

        $this->assertSame(2, \substr_count($tag, '.'), "Orchestrator tag {$tag} is not a release version");
        $this->assertTrue(\ctype_digit(\str_replace('.', '', $tag)), "Orchestrator tag {$tag} is not a release version");
        $this->assertTrue(\version_compare($tag, '5.0.0', '>='), "Orchestrator {$tag} is older than 5.0.0");
    }

    public function testPinsAnExecutorThatDeletesTempDirectoriesSafely(): void
    {
        $compose = $this->render();

        $image = $compose['services']['openruntimes-executor']['image'];
        $this->assertIsString($image);

        $separator = \strrpos($image, ':');
        $this->assertNotFalse($separator, "Executor image {$image} has no tag");

        $tag = \substr($image, $separator + 1);
        $this->assertTrue(
            \version_compare($tag, '1.3.10', '>='),
            "Executor {$tag} follows symlinks when it deletes runtime temp directories; 1.3.10 or later is required",
        );
    }

    public function testBuildsRunOnTheirOwnNetwork(): void
    {
        $compose = $this->render();
        $environment = $compose['services']['orchestrator']['environment'];

        foreach (['ORCHESTRATOR_NETWORK', 'DOCKER_NETWORK'] as $name) {
            $this->assertContains("{$name}=builds", $environment, "{$name} would put build containers next to the databases and Redis");
        }

        $this->assertArrayHasKey('builds', $compose['networks']);

        $members = [];
        foreach ($compose['services'] as $name => $service) {
            $networks = $service['networks'] ?? [];
            if (\in_array('builds', \array_is_list($networks) ? $networks : \array_keys($networks), true)) {
                $members[] = $name;
            }
        }
        \sort($members);

        $this->assertSame(['appwrite', 'orchestrator'], $members, 'Only the API and the orchestrator may share a network with build containers');
    }

    /**
     * @return \Iterator<string, array{array<string, mixed>}>
     */
    public static function installations(): \Iterator
    {
        yield 'postgresql combined' => [['database' => 'postgresql', 'topology' => 'combined']];
        yield 'mariadb combined' => [['database' => 'mariadb', 'topology' => 'combined']];
        yield 'mongodb combined' => [['database' => 'mongodb', 'topology' => 'combined']];
        yield 'postgresql separate' => [['database' => 'postgresql', 'topology' => 'separate']];
        yield 'local' => [['version' => 'local', 'hostPath' => '/tmp/appwrite']];
    }

    /**
     * @param array<string, mixed> $params
     */
    #[DataProvider('installations')]
    public function testLimitsOrchestratorToJobVolumes(array $params): void
    {
        $compose = $this->render($params);

        $allowed = \array_values(\array_filter(
            $compose['services']['orchestrator']['environment'],
            fn (string $variable): bool => \str_starts_with($variable, 'ALLOWED_VOLUMES='),
        ));

        $this->assertSame(['ALLOWED_VOLUMES=${_APP_BUILDS_VOLUME:-appwrite-builds},${_APP_DISTRIBUTION_VOLUME:-appwrite-distribution}'], $allowed, 'Job containers may only mount the builds and distribution volumes');
        $this->assertSame('appwrite-builds', $compose['volumes']['appwrite-builds']['name']);
        $this->assertSame('appwrite-distribution', $compose['volumes']['appwrite-distribution']['name']);
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    private function render(array $params = []): array
    {
        $yaml = $this->generator->render($params);
        $compose = \yaml_parse($yaml);

        $this->assertIsArray($compose);

        return $compose;
    }
}
