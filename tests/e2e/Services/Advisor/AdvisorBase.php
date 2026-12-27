<?php

namespace Tests\E2E\Services\Advisor;

use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\System\System;

trait AdvisorBase
{
    protected function serverHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
    }

    /**
     * Advisor read requests go straight to Rust when the Rust endpoint is set.
     *
     * @param array<string, mixed> $headers
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    protected function callAdvisor(string $method, string $path, array $headers, array $params = []): array
    {
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust === '') {
            return $this->client->call($method, $path, $headers, $params);
        }

        $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
        // A declined request must fail here instead of being served by the PHP fallback.
        $headers['x-appwrite-fallback'] = '1';
        $this->client->setEndpoint($rust);
        try {
            return $this->client->call($method, $path, $headers, $params);
        } finally {
            $this->client->setEndpoint($this->endpoint);
        }
    }

    protected function getReport(string $reportId, ?array $headers = null): array
    {
        return $this->callAdvisor(Client::METHOD_GET, '/reports/' . $reportId, $headers ?? $this->serverHeaders());
    }

    protected function listReports(array $params = [], ?array $headers = null): array
    {
        return $this->callAdvisor(Client::METHOD_GET, '/reports', $headers ?? $this->serverHeaders(), $params);
    }

    protected function getInsight(string $reportId, string $insightId, ?array $headers = null): array
    {
        return $this->callAdvisor(Client::METHOD_GET, '/reports/' . $reportId . '/insights/' . $insightId, $headers ?? $this->serverHeaders());
    }

    protected function listInsights(string $reportId, array $params = [], ?array $headers = null): array
    {
        return $this->callAdvisor(Client::METHOD_GET, '/reports/' . $reportId . '/insights', $headers ?? $this->serverHeaders(), $params);
    }

    /**
     * Runs the callback with the platform database, authorization off. No route creates reports or insights, so the tests store them here.
     */
    protected function withPlatform(callable $callback): mixed
    {
        $result = null;
        $failure = null;
        $run = function () use ($callback, &$result, &$failure): void {
            global $register;

            try {
                $result = $callback($register->get('databaseFactory')($register->get('pools'), $register->get('cache'), new Authorization(false))->platform());
            } catch (\Throwable $error) {
                $failure = $error;
            }
        };

        if (\Swoole\Coroutine::getCid() >= 0) {
            $run();
        } else {
            \Swoole\Coroutine\run($run);
        }

        if ($failure !== null) {
            throw $failure;
        }

        return $result;
    }

    /**
     * The same value with the keys of every map sorted, so two bodies compare whatever order their fields come in.
     */
    protected function sortKeys(mixed $value): mixed
    {
        if (!\is_array($value)) {
            return $value;
        }

        $value = \array_map($this->sortKeys(...), $value);
        if (!\array_is_list($value)) {
            \ksort($value);
        }

        return $value;
    }

    /**
     * The rows keyed by their ID, so a list compares whatever order it comes in.
     *
     * @param array<array<string, mixed>> $rows
     * @return array<string, array<string, mixed>>
     */
    protected function byId(array $rows): array
    {
        $rows = \array_column($rows, null, '$id');
        \ksort($rows);

        return $this->sortKeys($rows);
    }

    #[Group('projectReads')]
    public function testListReports(): void
    {
        $list = $this->listReports();

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertRustRead($list);
        $this->assertArrayHasKey('reports', $list['body']);
        $this->assertArrayHasKey('total', $list['body']);
        $this->assertIsArray($list['body']['reports']);
    }

    #[Group('projectReads')]
    public function testReadStoredReports(): void
    {
        $projectId = $this->getProject()['$id'];
        $other = $this->getProject(true);

        $performanceId = Id::unique();
        $indexId = Id::unique();
        $foreignId = Id::unique();
        $slowId = Id::unique();
        $missingIndexId = Id::unique();
        $titleId = Id::unique();
        $foreignInsightId = Id::unique();

        $analyzedAt = '2025-03-04T05:06:07.890+00:00';
        $insightAnalyzedAt = '2025-03-04T05:06:08.123+00:00';
        $dismissedAt = '2025-03-05T10:20:30.456+00:00';
        $cta = [
            'label' => 'Create missing index',
            'service' => 'tablesDB',
            'method' => 'createIndex',
            'params' => [
                'databaseId' => 'main',
                'tableId' => 'orders',
                'key' => '_idx_status',
                'type' => 'key',
                'columns' => ['status'],
                'lengths' => [128],
            ],
        ];

        try {
            $stored = $this->withPlatform(function (Database $platform) use ($projectId, $other, $performanceId, $indexId, $foreignId, $slowId, $missingIndexId, $titleId, $foreignInsightId, $analyzedAt, $insightAnalyzedAt, $dismissedAt, $cta): array {
                $project = $platform->getDocument('projects', $projectId);
                $otherProject = $platform->getDocument('projects', $other['$id']);

                $performance = $platform->createDocument('reports', new Document([
                    '$id' => $performanceId,
                    'projectInternalId' => $project->getSequence(),
                    'projectId' => $project->getId(),
                    'appId' => 'app-one',
                    'type' => 'lighthouse',
                    'title' => 'Page audit',
                    'summary' => 'Performance score 78. 2 opportunities found.',
                    'targetType' => 'urls',
                    'target' => 'https://example.com/',
                    'categories' => ['performance', 'accessibility'],
                    'analyzedAt' => $analyzedAt,
                ]));
                // Only the required attributes: the others must come back as the model's defaults.
                $index = $platform->createDocument('reports', new Document([
                    '$id' => $indexId,
                    'projectInternalId' => $project->getSequence(),
                    'projectId' => $project->getId(),
                    'type' => 'databaseAnalyzer',
                    'title' => 'Index review',
                    'targetType' => 'databases',
                    'target' => 'main',
                ]));
                $foreign = $platform->createDocument('reports', new Document([
                    '$id' => $foreignId,
                    'projectInternalId' => $otherProject->getSequence(),
                    'projectId' => $otherProject->getId(),
                    'type' => 'lighthouse',
                    'title' => 'Page audit of another project',
                    'targetType' => 'urls',
                    'target' => 'https://example.com/',
                ]));

                $platform->createDocument('insights', new Document([
                    '$id' => $slowId,
                    'projectInternalId' => $project->getSequence(),
                    'projectId' => $project->getId(),
                    'reportInternalId' => $performance->getSequence(),
                    'reportId' => $performance->getId(),
                    'type' => 'sitePerformance',
                    'severity' => 'critical',
                    'status' => 'active',
                    'resourceType' => 'sites',
                    'resourceId' => 'home',
                    'resourceInternalId' => $performance->getSequence(),
                    'title' => 'Slow first paint',
                    'summary' => 'The first paint takes **4.2 s**.',
                    'ctas' => [],
                    'analyzedAt' => $insightAnalyzedAt,
                ]));
                $platform->createDocument('insights', new Document([
                    '$id' => $missingIndexId,
                    'projectInternalId' => $project->getSequence(),
                    'projectId' => $project->getId(),
                    'reportInternalId' => $performance->getSequence(),
                    'reportId' => $performance->getId(),
                    'type' => 'tablesDBIndex',
                    'severity' => 'warning',
                    'status' => 'dismissed',
                    'resourceType' => 'indexes',
                    'resourceId' => '_idx_status',
                    'resourceInternalId' => $performance->getSequence(),
                    'parentResourceType' => 'tables',
                    'parentResourceId' => 'orders',
                    'title' => 'Missing index on table orders',
                    'summary' => 'Queries against `orders.status` scan the full table.',
                    'ctas' => [$cta],
                    'analyzedAt' => $insightAnalyzedAt,
                    'dismissedAt' => $dismissedAt,
                    'dismissedBy' => 'user-one',
                ]));
                // Only the required attributes.
                $platform->createDocument('insights', new Document([
                    '$id' => $titleId,
                    'projectInternalId' => $project->getSequence(),
                    'projectId' => $project->getId(),
                    'reportInternalId' => $performance->getSequence(),
                    'type' => 'siteSeo',
                    'severity' => 'info',
                    'status' => 'active',
                    'resourceType' => 'sites',
                    'resourceId' => 'home',
                    'resourceInternalId' => $performance->getSequence(),
                    'title' => 'Page has no title',
                ]));
                $platform->createDocument('insights', new Document([
                    '$id' => $foreignInsightId,
                    'projectInternalId' => $otherProject->getSequence(),
                    'projectId' => $otherProject->getId(),
                    'reportInternalId' => $foreign->getSequence(),
                    'reportId' => $foreign->getId(),
                    'type' => 'sitePerformance',
                    'severity' => 'critical',
                    'status' => 'active',
                    'resourceType' => 'sites',
                    'resourceId' => 'home',
                    'resourceInternalId' => $foreign->getSequence(),
                    'title' => 'Slow first paint of another project',
                ]));

                // The dates the database gave each row, in the format of the API.
                $dates = [];
                foreach (['reports' => [$performanceId, $indexId], 'insights' => [$slowId, $missingIndexId, $titleId]] as $collection => $ids) {
                    foreach ($ids as $id) {
                        $row = $platform->getDocument($collection, $id);
                        $dates[$id] = [
                            '$createdAt' => DateTime::formatTz($row->getCreatedAt()),
                            '$updatedAt' => DateTime::formatTz($row->getUpdatedAt()),
                        ];
                    }
                }

                return $dates;
            });

            $slow = [
                '$id' => $slowId,
                ...$stored[$slowId],
                'reportId' => $performanceId,
                'type' => 'sitePerformance',
                'severity' => 'critical',
                'status' => 'active',
                'resourceType' => 'sites',
                'resourceId' => 'home',
                'parentResourceType' => '',
                'parentResourceId' => '',
                'title' => 'Slow first paint',
                'summary' => 'The first paint takes **4.2 s**.',
                'ctas' => [],
                'analyzedAt' => $insightAnalyzedAt,
                'dismissedAt' => null,
                'dismissedBy' => '',
            ];
            $missingIndex = [
                '$id' => $missingIndexId,
                ...$stored[$missingIndexId],
                'reportId' => $performanceId,
                'type' => 'tablesDBIndex',
                'severity' => 'warning',
                'status' => 'dismissed',
                'resourceType' => 'indexes',
                'resourceId' => '_idx_status',
                'parentResourceType' => 'tables',
                'parentResourceId' => 'orders',
                'title' => 'Missing index on table orders',
                'summary' => 'Queries against `orders.status` scan the full table.',
                'ctas' => [$cta],
                'analyzedAt' => $insightAnalyzedAt,
                'dismissedAt' => $dismissedAt,
                'dismissedBy' => 'user-one',
            ];
            $title = [
                '$id' => $titleId,
                ...$stored[$titleId],
                'reportId' => '',
                'type' => 'siteSeo',
                'severity' => 'info',
                'status' => 'active',
                'resourceType' => 'sites',
                'resourceId' => 'home',
                'parentResourceType' => '',
                'parentResourceId' => '',
                'title' => 'Page has no title',
                'summary' => '',
                'ctas' => [],
                'analyzedAt' => null,
                'dismissedAt' => null,
                'dismissedBy' => '',
            ];
            $insights = $this->byId([$slow, $missingIndex, $title]);

            $performance = [
                '$id' => $performanceId,
                ...$stored[$performanceId],
                'appId' => 'app-one',
                'type' => 'lighthouse',
                'title' => 'Page audit',
                'summary' => 'Performance score 78. 2 opportunities found.',
                'targetType' => 'urls',
                'target' => 'https://example.com/',
                'categories' => ['performance', 'accessibility'],
                'analyzedAt' => $analyzedAt,
            ];
            $index = [
                '$id' => $indexId,
                ...$stored[$indexId],
                'appId' => '',
                'type' => 'databaseAnalyzer',
                'title' => 'Index review',
                'summary' => '',
                'targetType' => 'databases',
                'target' => 'main',
                'categories' => [],
                'analyzedAt' => null,
            ];

            // A report compares apart from its insights, which come in no set order.
            $assertReport = function (array $expected, array $expectedInsights, array $actual): void {
                $this->assertIsArray($actual['insights'] ?? null);
                $this->assertSame($expectedInsights, $this->byId($actual['insights']));
                unset($actual['insights']);
                $this->assertSame($this->sortKeys($expected), $this->sortKeys($actual));
            };

            /**
             * Test for SUCCESS
             */
            $report = $this->getReport($performanceId);
            $this->assertSame(200, $report['headers']['status-code'], \json_encode($report['body']));
            $this->assertRustRead($report);
            $this->assertCount(3, $report['body']['insights']);
            $assertReport($performance, $insights, $report['body']);

            $report = $this->getReport($indexId);
            $this->assertSame(200, $report['headers']['status-code'], \json_encode($report['body']));
            $assertReport($index, [], $report['body']);

            $list = $this->listReports();
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(2, $list['body']['total']);
            $listed = \array_column($list['body']['reports'], null, '$id');
            $this->assertEqualsCanonicalizing([$performanceId, $indexId], \array_keys($listed));
            $assertReport($performance, $insights, $listed[$performanceId]);
            $assertReport($index, [], $listed[$indexId]);

            $list = $this->listReports(['queries' => [Query::equal('targetType', ['databases'])->toString()]]);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(1, $list['body']['total']);
            $this->assertSame([$indexId], \array_column($list['body']['reports'], '$id'));

            $list = $this->listReports(['queries' => [Query::equal('type', ['lighthouse'])->toString()]]);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(1, $list['body']['total']);
            $this->assertSame([$performanceId], \array_column($list['body']['reports'], '$id'));

            $list = $this->listReports(['queries' => [Query::orderAsc('type')->toString(), Query::limit(1)->toString()]]);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(2, $list['body']['total']);
            $this->assertSame([$indexId], \array_column($list['body']['reports'], '$id'));

            $list = $this->listReports(['queries' => [Query::orderDesc('type')->toString()], 'total' => false]);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(0, $list['body']['total']);
            $this->assertSame([$performanceId, $indexId], \array_column($list['body']['reports'], '$id'));

            $list = $this->listInsights($performanceId);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertRustRead($list);
            $this->assertSame(3, $list['body']['total']);
            $this->assertSame($insights, $this->byId($list['body']['insights']));

            $list = $this->listInsights($performanceId, ['queries' => [Query::equal('severity', ['critical'])->toString()]]);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(1, $list['body']['total']);
            $this->assertSame($this->byId([$slow]), $this->byId($list['body']['insights']));

            $list = $this->listInsights($performanceId, ['queries' => [Query::equal('resourceType', ['sites'])->toString(), Query::orderDesc('severity')->toString(), Query::limit(1)->toString()]]);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(2, $list['body']['total']);
            $this->assertSame([$titleId], \array_column($list['body']['insights'], '$id'));

            $list = $this->listInsights($performanceId, ['total' => false]);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(0, $list['body']['total']);
            $this->assertCount(3, $list['body']['insights']);

            $list = $this->listInsights($indexId);
            $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']));
            $this->assertSame(0, $list['body']['total']);
            $this->assertSame([], $list['body']['insights']);

            foreach ([$slow, $missingIndex, $title] as $expected) {
                $insight = $this->getInsight($performanceId, $expected['$id']);
                $this->assertSame(200, $insight['headers']['status-code'], \json_encode($insight['body']));
                $this->assertRustRead($insight);
                $this->assertSame($this->sortKeys($expected), $this->sortKeys($insight['body']));
            }

            /**
             * Test for FAILURE
             */
            // A report of another project does not exist for this one, and neither does anything under it.
            $missing = $this->getReport($foreignId);
            $this->assertSame(404, $missing['headers']['status-code']);
            $this->assertSame('report_not_found', $missing['body']['type']);

            $missing = $this->listInsights($foreignId);
            $this->assertSame(404, $missing['headers']['status-code']);
            $this->assertSame('report_not_found', $missing['body']['type']);

            $missing = $this->getInsight($foreignId, $foreignInsightId);
            $this->assertSame(404, $missing['headers']['status-code']);
            $this->assertSame('report_not_found', $missing['body']['type']);

            // An insight is only found under its own report, in its own project.
            $missing = $this->getInsight($performanceId, $foreignInsightId);
            $this->assertSame(404, $missing['headers']['status-code']);
            $this->assertSame('insight_not_found', $missing['body']['type']);

            $missing = $this->getInsight($indexId, $slowId);
            $this->assertSame(404, $missing['headers']['status-code']);
            $this->assertSame('insight_not_found', $missing['body']['type']);

            $missing = $this->getInsight($performanceId, Id::unique());
            $this->assertSame(404, $missing['headers']['status-code']);
            $this->assertSame('insight_not_found', $missing['body']['type']);
        } finally {
            $this->withPlatform(function (Database $platform) use ($performanceId, $indexId, $foreignId, $slowId, $missingIndexId, $titleId, $foreignInsightId): void {
                foreach (['insights' => [$slowId, $missingIndexId, $titleId, $foreignInsightId], 'reports' => [$performanceId, $indexId, $foreignId]] as $collection => $ids) {
                    foreach ($ids as $id) {
                        if (!$platform->getDocument($collection, $id)->isEmpty()) {
                            $platform->deleteDocument($collection, $id);
                        }
                    }
                }
            });
        }
    }

    public function testGetReportMissing(): void
    {
        $missing = $this->getReport(Id::unique());

        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('report_not_found', $missing['body']['type']);
    }

    public function testListInsightsMissingReport(): void
    {
        $missing = $this->listInsights(Id::unique());

        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('report_not_found', $missing['body']['type']);
    }

    public function testGetInsightMissingReport(): void
    {
        $missing = $this->getInsight(Id::unique(), Id::unique());

        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('report_not_found', $missing['body']['type']);
    }

    public function testReportsCreateAndUpdateNotExposed(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/reports', $this->serverHeaders(), [
            'reportId' => Id::unique(),
            'type' => 'audit',
            'title' => 'Read-only check',
            'targetType' => 'sites',
            'target' => 'home',
        ]);
        $this->assertSame(404, $create['headers']['status-code']);

        $update = $this->client->call(Client::METHOD_PATCH, '/reports/' . Id::unique(), $this->serverHeaders(), [
            'title' => 'Read-only check',
        ]);
        $this->assertSame(404, $update['headers']['status-code']);
    }

    public function testDeleteReportMissing(): void
    {
        $delete = $this->client->call(Client::METHOD_DELETE, '/reports/' . Id::unique(), $this->serverHeaders());
        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('report_not_found', $delete['body']['type']);
    }

    public function testInsightsCreateUpdateDeleteNotExposed(): void
    {
        $create = $this->client->call(
            Client::METHOD_POST,
            '/reports/' . Id::unique() . '/insights',
            $this->serverHeaders(),
            []
        );
        $this->assertSame(404, $create['headers']['status-code']);

        $update = $this->client->call(
            Client::METHOD_PATCH,
            '/reports/' . Id::unique() . '/insights/' . Id::unique(),
            $this->serverHeaders(),
            ['status' => 'dismissed']
        );
        $this->assertSame(404, $update['headers']['status-code']);

        $delete = $this->client->call(
            Client::METHOD_DELETE,
            '/reports/' . Id::unique() . '/insights/' . Id::unique(),
            $this->serverHeaders()
        );
        $this->assertSame(404, $delete['headers']['status-code']);
    }
}
