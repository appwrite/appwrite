<?php

declare(strict_types=1);

namespace Tests\Unit\Docker\Compose;

use Appwrite\Docker\Compose\Generator;
use Appwrite\Network\Https;
use PHPUnit\Framework\TestCase;

final class GeneratorTest extends TestCase
{
    private const array HTTPS_REDIRECT_LABELS = [
        'traefik.http.routers.appwrite_https_redirect.entrypoints=appwrite_web',
        'traefik.http.routers.appwrite_https_redirect.rule=(Host(`${_APP_DOMAIN}`) || Host(`${_APP_CONSOLE_DOMAIN:-${_APP_DOMAIN}}`)) && !Host(`localhost`) && !PathPrefix(`/.well-known/acme-challenge`)',
        'traefik.http.routers.appwrite_https_redirect.priority=2000',
        'traefik.http.routers.appwrite_https_redirect.middlewares=appwrite_https_redirect',
        'traefik.http.routers.appwrite_https_redirect.service=noop@internal',
        'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.scheme=https',
        'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.permanent=true',
    ];

    private const string ENTRYPOINT_WEB = 'appwrite_web';

    private const string ROUTER_LABEL_PREFIX = 'traefik.http.routers.';

    private const array ROUTER_PROPERTIES = ['entrypoints', 'rule', 'priority'];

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

    public function testOrchestratorAttachesOnlyTheBuildsVolume(): void
    {
        $orchestrator = $this->render()['services']['orchestrator'];

        $this->assertContains('ALLOWED_VOLUMES=${_APP_BUILDS_VOLUME:-appwrite-builds}', $orchestrator['environment'], 'The orchestrator must allow only the builds volume');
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

    public function testLeavesOutHttpsRedirectByDefault(): void
    {
        $default = $this->generator->render([]);

        $this->assertStringNotContainsString(Generator::ROUTER_HTTPS_REDIRECT, $default);
        $this->assertSame($default, $this->generator->render([
            'httpsRedirect' => false,
            'httpsPort' => '8443',
        ]), 'A disabled redirect must render the same file as before the redirect existed');
    }

    public function testAddsHttpsRedirectToTheApiOnly(): void
    {
        $default = $this->render();
        $compose = $this->render([
            'httpsRedirect' => true,
        ]);

        $this->assertSame([
            ...$default['services']['appwrite']['labels'],
            ...self::HTTPS_REDIRECT_LABELS,
        ], $compose['services']['appwrite']['labels']);

        $rule = $this->findLabel($compose['services']['appwrite']['labels'], 'traefik.http.routers.appwrite_https_redirect.rule');

        $this->assertStringContainsString('!PathPrefix(`/.well-known/acme-challenge`)', $rule, 'ACME HTTP-01 challenges must stay on :80');
        $this->assertStringNotContainsString(Generator::ROUTER_HTTPS_REDIRECT . '.redirectscheme.port', \implode("\n", $compose['services']['appwrite']['labels']));

        unset($default['services']['appwrite']['labels'], $compose['services']['appwrite']['labels']);

        $this->assertSame($default, $compose, 'Only the labels of the appwrite service may change');
    }

    public function testHttpsRedirectSparesLocalhost(): void
    {
        $compose = $this->render([
            'httpsRedirect' => true,
        ]);

        $rule = $this->findLabel($compose['services']['appwrite']['labels'], 'traefik.http.routers.appwrite_https_redirect.rule');
        [$hosts, $exclusions] = \explode(') && ', $rule, 2);

        $this->assertStringContainsString('Host(`${_APP_DOMAIN}`)', $hosts);
        $this->assertStringContainsString('Host(`${_APP_CONSOLE_DOMAIN:-${_APP_DOMAIN}}`)', $hosts);
        $this->assertStringStartsWith('!Host(`' . Https::LOCALHOST . '`) && ', $exclusions, 'Either domain set to localhost must keep plain HTTP, which the server exempts from forced HTTPS');
    }

    public function testAddsHttpsRedirectPort(): void
    {
        $compose = $this->render([
            'httpsRedirect' => true,
            'httpsPort' => '8443',
        ]);

        $labels = $compose['services']['appwrite']['labels'];

        $this->assertSame('8443', $this->findLabel($labels, 'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.port'));
        $this->assertSame([
            ...self::HTTPS_REDIRECT_LABELS,
            'traefik.http.middlewares.appwrite_https_redirect.redirectscheme.port=8443',
        ], \array_slice($labels, -\count(self::HTTPS_REDIRECT_LABELS) - 1));
    }

    public function testHttpsRedirectOutranksEveryWebRouter(): void
    {
        $compose = $this->render([
            'httpsRedirect' => true,
        ]);

        $routers = [];
        foreach ($compose['services'] as $service) {
            foreach ($service['labels'] ?? [] as $key => $value) {
                if (\is_int($key)) {
                    [$key, $value] = \explode('=', (string) $value, 2);
                }
                if (!\str_starts_with($key, self::ROUTER_LABEL_PREFIX)) {
                    continue;
                }
                $parts = \explode('.', \substr($key, \strlen(self::ROUTER_LABEL_PREFIX)), 2);
                if (\count($parts) === 2 && \in_array($parts[1], self::ROUTER_PROPERTIES, true)) {
                    $routers[$parts[0]][$parts[1]] = (string) $value;
                }
            }
        }

        $redirect = (int) $routers[Generator::ROUTER_HTTPS_REDIRECT]['priority'];
        unset($routers[Generator::ROUTER_HTTPS_REDIRECT]);

        $priorities = [];
        foreach ($routers as $name => $router) {
            $entrypoints = \explode(',', $router['entrypoints'] ?? self::ENTRYPOINT_WEB);
            if (!\in_array(self::ENTRYPOINT_WEB, $entrypoints, true)) {
                continue;
            }
            $priorities[$name] = isset($router['priority']) ? (int) $router['priority'] : \strlen($router['rule'] ?? '');
        }

        $this->assertNotEmpty($priorities, 'The template must route plain HTTP on ' . self::ENTRYPOINT_WEB);
        $this->assertGreaterThan(\max($priorities), $redirect, 'The HTTPS redirect must win every router on ' . self::ENTRYPOINT_WEB . ', including the Rust API\'s module prefixes');
        $this->assertLessThan(PHP_INT_MAX - 1000, $redirect, 'Traefik reserves priorities above MaxInt-1000 for its internal routers');
    }

    /**
     * @param list<string> $labels
     */
    private function findLabel(array $labels, string $key): string
    {
        foreach ($labels as $label) {
            if (\str_starts_with($label, $key . '=')) {
                return \substr($label, \strlen($key) + 1);
            }
        }

        $this->fail("Label {$key} is missing");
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
