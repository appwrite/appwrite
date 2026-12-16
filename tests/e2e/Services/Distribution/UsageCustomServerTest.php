<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Query;
use Utopia\System\System;

final class UsageCustomServerTest extends Scope
{
    use DistributionBase;
    use GiteaRepositories;
    use MockStores;
    use RunnersBase;
    use ProjectCustom;
    use SideServer;

    private const int METERED = 15;

    private const float OCCUPANCY = 57.4;

    private const int USAGE_TIMEOUT = 180_000;

    private const int QUIET_WINDOW = 20_000;

    private const array FUNCTION_BUILD_METRICS = [
        METRIC_BUILDS,
        METRIC_BUILDS_SUCCESS,
        METRIC_BUILDS_FAILED,
        METRIC_BUILDS_STORAGE,
        METRIC_BUILDS_COMPUTE,
        METRIC_BUILDS_COMPUTE_SUCCESS,
        METRIC_BUILDS_COMPUTE_FAILED,
        METRIC_BUILDS_MB_SECONDS,
    ];

    public function testListUsageEventsForSubmission(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        $prepared = $this->prepareGoogleRelease(self::METERED);
        $appId = $prepared['appId'];

        $created = $this->createSubmission($appId, [
            'releaseId' => $prepared['releaseId'],
            'targetId' => $prepared['targetId'],
            'artifactId' => $prepared['artifactId'],
            'track' => 'internal',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->awaitSubmission($appId, $created['body']['$id'], 'published');

        $headers = $this->usageHeaders();
        $expected = [
            METRIC_DISTRIBUTION_ARTIFACTS_INBOUND => $prepared['size'],
            METRIC_DISTRIBUTION_SIGNING => 1,
            METRIC_DISTRIBUTION_SUBMISSIONS => 1,
            METRIC_DISTRIBUTION_SUBMISSIONS_SUCCESS => 1,
            METRIC_DISTRIBUTION_SUBMISSIONS_FAILED => 0,
        ];

        /**
         * Test for SUCCESS
         */
        $this->assertEventually(function () use ($headers, $appId, $expected): void {
            $this->assertSame($expected, $this->usageTotals($headers, \array_keys($expected), $appId));
        }, 120_000, 1000);

        /**
         * Test for FAILURE
         */
        $denied = $this->client->call(Client::METHOD_GET, '/usage/events', [
            ...$headers,
            'x-appwrite-key' => $this->getNewKey(['distribution.read']),
        ], [
            'metrics' => [METRIC_DISTRIBUTION_SUBMISSIONS],
        ]);
        $this->assertSame(401, $denied['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $denied['body']['type']);
    }

    public function testIosBuildComputeIsMetered(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        if (empty(System::getEnv('_APP_VCS_GITEA_CLIENT_ID')) || empty(System::getEnv('_APP_VCS_GITEA_CLIENT_SECRET'))) {
            $this->markTestSkipped('Gitea VCS is not configured.');
        }

        $prepared = $this->prepareIosBuild();
        $appId = $prepared['appId'];
        $runner = $this->enrol($prepared['labels']);
        $build = $this->createIosBuild($prepared, ['versionName' => '1.0.' . \random_int(1, 999999)]);
        $lease = $this->awaitLease($runner);
        $this->assertSame($build['$id'], $lease['buildId']);

        $opened = $this->postEvents($runner, $lease, $this->opening($lease));
        $this->assertSame(204, $opened['headers']['status-code'], \json_encode($opened['body']));

        $ipa = \random_bytes(4096);
        $this->upload($runner, $lease, $ipa);
        $closed = $this->postEvents($runner, $lease, $this->closing($lease, $this->outcome($prepared, $build, $ipa), self::OCCUPANCY));
        $this->assertSame(204, $closed['headers']['status-code'], \json_encode($closed['body']));

        $ready = $this->awaitBuild($appId, $build['$id'], ['ready']);
        $this->retire($runner);

        /**
         * Test for SUCCESS
         */
        $this->assertSame((int) \round(self::OCCUPANCY), $ready['duration']);

        $headers = $this->usageHeaders();
        $expected = [
            METRIC_DISTRIBUTION_BUILDS => 1,
            METRIC_DISTRIBUTION_BUILDS_SUCCESS => 1,
            METRIC_DISTRIBUTION_BUILDS_FAILED => 0,
            \str_replace('{platform}', 'ios', METRIC_DISTRIBUTION_BUILDS_PLATFORM_COMPUTE) => (int) \round(self::OCCUPANCY) * 1000,
            \str_replace('{platform}', 'android', METRIC_DISTRIBUTION_BUILDS_PLATFORM_COMPUTE) => 0,
        ];
        $untouched = \array_fill_keys(self::FUNCTION_BUILD_METRICS, 0);

        $this->assertEventually(function () use ($headers, $appId, $expected, $untouched): void {
            $this->assertSame($expected, $this->usageTotals($headers, \array_keys($expected), $appId));
            $this->assertSame($untouched, $this->usageTotals($headers, self::FUNCTION_BUILD_METRICS), 'No Functions or Sites build metric moves for a Distribution build.');
        }, self::USAGE_TIMEOUT, 2000);

        $this->assertStays(
            fn (): array => [
                ...$this->usageTotals($headers, \array_keys($expected), $appId),
                ...$this->usageTotals($headers, self::FUNCTION_BUILD_METRICS),
            ],
            [...$expected, ...$untouched],
            'An iOS build is metered once',
            self::QUIET_WINDOW,
        );
    }

    /**
     * @return array<string, string>
     */
    private function usageHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['usage.read']),
        ];
    }

    /**
     * Totals over the default window, of one app when an app ID is given, otherwise of the whole project.
     *
     * @param array<string, string> $headers
     * @param list<string> $metrics
     * @return array<string, int>
     */
    private function usageTotals(array $headers, array $metrics, string $appId = ''): array
    {
        $usage = $this->client->call(Client::METHOD_GET, '/usage/events', $headers, [
            'metrics' => $metrics,
            'queries' => $appId === '' ? [] : [Query::equal('resourceId', [$appId])->toString()],
        ]);
        $this->assertSame(200, $usage['headers']['status-code'], \json_encode($usage['body']));

        $totals = \array_fill_keys($metrics, 0);
        foreach ($usage['body']['metrics'] as $metric) {
            if (\array_key_exists($metric['metric'], $totals)) {
                $totals[$metric['metric']] += (int) \array_sum(\array_column($metric['points'], 'value'));
            }
        }

        return $totals;
    }
}
