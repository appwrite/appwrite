<?php

declare(strict_types=1);

namespace Tests\E2E\General;

use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Security\Catalog;
use Tests\E2E\Services\Distribution\DistributionBase;

final class DistributionDisabledTest extends Scope
{
    use DistributionBase;
    use ProjectCustom;
    use SideServer;

    /**
     * Required body params of the undocumented routes whose action is only reached with them.
     *
     * @var array<string, array<string, mixed>>
     */
    private const array BODIES = [
        'POST /v1/distribution/runners' => ['name' => 'Runner', 'platform' => 'macos'],
        'PATCH /v1/distribution/runners/:runnerId' => ['status' => 'online'],
        'PATCH /v1/distribution/runners/:runnerId/leases/:leaseId/status' => ['status' => 'queued'],
        'POST /v1/distribution/runners/:runnerId/leases/:leaseId/events' => ['events' => []],
    ];

    /**
     * Every undocumented Distribution route on the live router, with its path params set to `missing`.
     * These routes carry no SDK namespace (tests/unit/SDK/DistributionMethodsTest.php), so the api hook
     * cannot switch them off and each action has to refuse on its own.
     *
     * @return iterable<string, array{string, string, array<string, mixed>}>
     */
    public static function unscopedRoutes(): iterable
    {
        foreach (Catalog::load() as $route) {
            if ($route->docs || !\str_starts_with($route->path, '/v1/distribution/')) {
                continue;
            }

            $segments = \array_map(
                static fn (string $segment): string => \str_starts_with($segment, ':') ? 'missing' : $segment,
                \explode('/', \substr($route->path, \strlen('/v1'))),
            );

            yield $route->id() => [$route->method, \implode('/', $segments), self::BODIES[$route->id()] ?? []];
        }
    }

    #[DataProvider('routes')]
    public function testRouteIsDisabledForKeys(string $method, string $path, string $scope): void
    {
        $this->skipWhenEnabled();

        $response = $this->client->call($method, $path, $this->headers());

        $this->assertSame(403, $response['headers']['status-code'], $method . ' ' . $path . ' answered a key while disabled');
        $this->assertSame('general_service_disabled', $response['body']['type']);
    }

    #[DataProvider('routes')]
    public function testRouteIsDisabledForConsole(string $method, string $path, string $scope): void
    {
        $this->skipWhenEnabled();

        $response = $this->client->call($method, $path, [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertSame(403, $response['headers']['status-code'], $method . ' ' . $path . ' answered the console while disabled');
        $this->assertSame('general_service_disabled', $response['body']['type']);
    }

    /**
     * @param array<string, mixed> $params
     */
    #[DataProvider('unscopedRoutes')]
    public function testUnscopedRouteIsDisabled(string $method, string $path, array $params): void
    {
        $this->skipWhenEnabled();

        $response = $this->client->call($method, $path, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $params);

        $this->assertSame(403, $response['headers']['status-code'], $method . ' ' . $path . ' answered while disabled: ' . \json_encode($response['body']));
        $this->assertSame('general_service_disabled', $response['body']['type']);
    }

    private function skipWhenEnabled(): void
    {
        if ($this->getConsoleVariables()['_APP_DISTRIBUTION_ENABLED'] ?? false) {
            $this->markTestSkipped('_APP_DISTRIBUTION is enabled on this stack; disabled-mode coverage needs a stack with _APP_DISTRIBUTION=disabled');
        }
    }
}
