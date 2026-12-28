<?php

namespace Utopia\Migration\Tests\Sources;

use Override;
use PHPUnit\Framework\TestCase;
use Utopia\Migration\Cache;
use Utopia\Migration\RateLimitedException;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Analytics\Breakdown;
use Utopia\Migration\Sources\Plausible;
use Utopia\Migration\Tests\Network\Server;
use Utopia\Migration\Warning;

final class PlausibleTest extends TestCase
{
    private Server $server;

    #[Override]
    protected function setUp(): void
    {
        $this->server = new Server();
    }

    #[Override]
    protected function tearDown(): void
    {
        $this->server->stop();
    }

    public function testReportCountsDaysWithVisitorsForEachType(): void
    {
        $report = $this->source()->report([Resource::TYPE_ANALYTICS_VISITORS, Resource::TYPE_ANALYTICS_SOURCES]);

        $this->assertSame([
            Resource::TYPE_ANALYTICS_VISITORS => 3,
            Resource::TYPE_ANALYTICS_SOURCES => 3,
        ], $report);
        $this->assertCount(1, $this->server->getRequests());
    }

    public function testReportCountsOnlyDaysFromEachTypeCursor(): void
    {
        $source = $this->source(cursors: [
            Resource::TYPE_ANALYTICS_VISITORS => '2024-02-01',
            Resource::TYPE_ANALYTICS_SOURCES => '2024-02-03',
        ]);

        $report = $source->report([Resource::TYPE_ANALYTICS_VISITORS, Resource::TYPE_ANALYTICS_PAGES, Resource::TYPE_ANALYTICS_SOURCES]);

        $this->assertSame([
            Resource::TYPE_ANALYTICS_VISITORS => 1,
            Resource::TYPE_ANALYTICS_PAGES => 3,
            Resource::TYPE_ANALYTICS_SOURCES => 0,
        ], $report);
        $this->assertCount(1, $this->server->getRequests());
    }

    public function testReportRefusesAnInvalidKey(): void
    {
        $this->expectExceptionCode(401);
        $this->expectExceptionMessage('Plausible refused the API key or the site ID');

        $this->source(key: 'wrong')->report();
    }

    public function testReportExplainsAPlanWithoutTheStatsAPI(): void
    {
        $this->expectExceptionCode(402);
        $this->expectExceptionMessage('Stats API is a Business plan feature');

        $this->source('locked.example.com')->report();
    }

    public function testExportQueriesOneDimensionAMonthAtATime(): void
    {
        $this->export($this->source(), [Resource::TYPE_ANALYTICS_SOURCES]);

        $queries = \array_map($this->query(...), $this->server->getRequests());

        $this->assertSame([['2024-01-30', '2024-01-31'], ['2024-02-01', '2024-02-02']], \array_column($queries, 'date_range'));
        $this->assertSame(['time:day', 'visit:source'], $queries[0]['dimensions']);
        $this->assertSame(['visitors', 'visits', 'pageviews', 'events', 'bounce_rate', 'visit_duration'], $queries[0]['metrics']);
    }

    public function testExportGroupsRowsByDay(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_VISITORS]);

        $this->assertSame(['2024-01-30', '2024-01-31', '2024-02-01'], \array_keys($exported[Resource::TYPE_ANALYTICS_VISITORS]));
        $this->assertSame([[
            'value' => '',
            'visitors' => 12,
            'visits' => 14,
            'pageviews' => 30,
            'events' => 33,
            'bounces' => 7,
            'visit_duration' => 861,
        ]], $exported[Resource::TYPE_ANALYTICS_VISITORS]['2024-01-30']);
    }

    public function testExportMapsValuesAndSumsThoseThatMeet(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_SOURCES, Resource::TYPE_ANALYTICS_DEVICES]);

        $sources = \array_column($exported[Resource::TYPE_ANALYTICS_SOURCES]['2024-01-30'], null, 'value');
        $this->assertSame(['google.com', '', 't.co', 'news.ycombinator.com'], \array_keys($sources));
        $this->assertSame(3, $sources['t.co']['visitors']);
        $this->assertSame(3, $sources['t.co']['bounces']);
        $this->assertSame('bing.com', $exported[Resource::TYPE_ANALYTICS_SOURCES]['2024-01-31'][0]['value']);

        $devices = \array_column($exported[Resource::TYPE_ANALYTICS_DEVICES]['2024-01-30'], 'visitors', 'value');
        $this->assertSame(['smartphone' => 7, 'desktop' => 5], $devices);
    }

    public function testEventNamesCarryEventMetricsOfCustomEventsOnly(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_EVENT_NAMES]);

        $query = $this->query($this->server->getRequests()[0]);
        $this->assertSame(['visitors', 'pageviews', 'events'], $query['metrics']);
        $this->assertSame([], $query['filters']);
        $this->assertSame([[
            'value' => 'Signup',
            'visitors' => 2,
            'visits' => 0,
            'pageviews' => 0,
            'events' => 3,
            'bounces' => 0,
            'visit_duration' => 0,
        ]], $exported[Resource::TYPE_ANALYTICS_EVENT_NAMES]['2024-01-30']);
    }

    public function testHostnamesCarryEventMetrics(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_HOSTNAMES]);

        $query = $this->query($this->server->getRequests()[0]);
        $this->assertSame(['time:day', 'event:hostname'], $query['dimensions']);
        $this->assertSame(['visitors', 'pageviews', 'events'], $query['metrics']);
        $this->assertSame([[
            'value' => 'docs.example.com',
            'visitors' => 5,
            'visits' => 0,
            'pageviews' => 9,
            'events' => 11,
            'bounces' => 0,
            'visit_duration' => 0,
        ]], $exported[Resource::TYPE_ANALYTICS_HOSTNAMES]['2024-01-30']);
    }

    public function testChannelsMapOntoTheLiveChannelsAndSum(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_CHANNELS]);

        $this->assertSame(['time:day', 'visit:channel'], $this->query($this->server->getRequests()[0])['dimensions']);
        $channels = \array_column($exported[Resource::TYPE_ANALYTICS_CHANNELS]['2024-01-30'], 'visitors', 'value');
        $this->assertSame(['search' => 6, 'paid' => 5, 'direct' => 2], $channels);
    }

    public function testUtmContentsAndTermsStoreAnUnsetValueAsEmpty(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_UTM_CONTENTS, Resource::TYPE_ANALYTICS_UTM_TERMS]);

        $contents = \array_column($exported[Resource::TYPE_ANALYTICS_UTM_CONTENTS]['2024-01-30'], 'visitors', 'value');
        $this->assertSame(['' => 9, 'hero_button' => 3], $contents);

        $terms = \array_column($exported[Resource::TYPE_ANALYTICS_UTM_TERMS]['2024-01-30'], 'visitors', 'value');
        $this->assertSame(['' => 8, 'open source' => 2], $terms);
    }

    public function testRegionsAreReadByName(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_REGIONS]);

        $this->assertSame(['time:day', 'visit:region_name'], $this->query($this->server->getRequests()[0])['dimensions']);
        $regions = \array_column($exported[Resource::TYPE_ANALYTICS_REGIONS]['2024-01-30'], 'visitors', 'value');
        $this->assertSame(['California' => 8, 'Hesse' => 2], $regions);
    }

    public function testEntryPagesCarrySessionMetricsWithoutEventMetrics(): void
    {
        $exported = $this->export($this->source(), [Resource::TYPE_ANALYTICS_ENTRY_PAGES]);

        $query = $this->query($this->server->getRequests()[0]);
        $this->assertSame(['visitors', 'visits', 'bounce_rate', 'visit_duration'], $query['metrics']);
        $this->assertSame([[
            'value' => '/pricing',
            'visitors' => 4,
            'visits' => 5,
            'pageviews' => 0,
            'events' => 0,
            'bounces' => 2,
            'visit_duration' => 600,
        ]], $exported[Resource::TYPE_ANALYTICS_ENTRY_PAGES]['2024-01-30']);
    }

    public function testExportKeepsTheTopValuesOfEachDayAndWarns(): void
    {
        $source = $this->source('large.example.com', endDate: '2024-01-31');

        $exported = $this->export($source, [Resource::TYPE_ANALYTICS_PAGES]);

        $this->assertCount(2, $this->server->getRequests());
        foreach (['2024-01-30', '2024-01-31'] as $day) {
            $rows = $exported[Resource::TYPE_ANALYTICS_PAGES][$day];
            $this->assertCount(Plausible::TOP_VALUES, $rows);
            $this->assertSame('/1', $rows[0]['value']);
            $this->assertSame('/5000', $rows[Plausible::TOP_VALUES - 1]['value']);
        }

        $this->assertCount(1, $source->getWarnings());
        $warning = $source->getWarnings()[0];
        $this->assertInstanceOf(Warning::class, $warning);
        $this->assertSame(Resource::TYPE_ANALYTICS_PAGES, $warning->getResourceName());
        $this->assertStringContainsString('dropped 2 more on 2 days', $warning->getMessage());
        $this->assertSame([], $source->getErrors());
    }

    public function testRateLimitWaitsForRetryAfter(): void
    {
        $report = $this->source('busy.example.com')->report([Resource::TYPE_ANALYTICS_VISITORS]);

        $this->assertSame([Resource::TYPE_ANALYTICS_VISITORS => 3], $report);
        $this->assertCount(2, $this->server->getRequests());
    }

    public function testRateLimitPastTheWaitLimitThrowsWithTheCursorsSoFar(): void
    {
        $source = $this->source('throttled.example.com');

        try {
            $this->export($source, [Resource::TYPE_ANALYTICS_VISITORS, Resource::TYPE_ANALYTICS_PAGES]);
            $this->fail('Expected the rate limit to stop the export');
        } catch (RateLimitedException $error) {
            $this->assertSame(429, $error->getCode());
            $this->assertSame(3600, $error->getRetryAfter());
        }

        $this->assertSame([], $source->getErrors());
        $this->assertSame([Resource::TYPE_ANALYTICS_VISITORS => '2024-02-01'], $source->getCursors());
        $this->assertCount(2, $this->server->getRequests());
    }

    public function testReportPastTheWaitLimitThrowsRateLimited(): void
    {
        $this->expectException(RateLimitedException::class);

        $this->source('limited.example.com')->report();
    }

    public function testCursorSkipsChunksAlreadyHandedOver(): void
    {
        $source = $this->source(cursors: [Resource::TYPE_ANALYTICS_VISITORS => '2024-02-01']);

        $exported = $this->export($source, [Resource::TYPE_ANALYTICS_VISITORS]);

        $this->assertSame(['2024-02-01'], \array_keys($exported[Resource::TYPE_ANALYTICS_VISITORS]));
        $this->assertSame([['2024-02-01', '2024-02-02']], \array_column(\array_map($this->query(...), $this->server->getRequests()), 'date_range'));
        $this->assertSame([Resource::TYPE_ANALYTICS_VISITORS => '2024-02-03'], $source->getCursors());
    }

    public function testEmptyChunkSendsNoBatchButAdvancesTheCursor(): void
    {
        $source = $this->source();
        $cache = new Cache();
        $source->registerCache($cache);

        $batches = [];
        $source->run([Resource::TYPE_ANALYTICS_SOURCES], function (array $breakdowns) use (&$batches, $source) {
            $chunks = [];
            foreach ($breakdowns as $breakdown) {
                /** @var Breakdown $breakdown */
                $chunks[] = $breakdown->getChunkStart().'/'.$breakdown->getChunkEnd();
            }
            $batches[] = ['chunks' => \array_values(\array_unique($chunks)), 'cursors' => $source->getCursors()];
        });

        // The chunk is handed over before the cursor moves past it
        $this->assertSame([['chunks' => ['2024-01-30/2024-01-31'], 'cursors' => []]], $batches);
        $this->assertSame([Resource::TYPE_ANALYTICS_SOURCES => '2024-02-03'], $source->getCursors());
    }

    /**
     * @param array<string, string> $cursors
     */
    private function source(string $siteId = 'example.com', string $key = 'secret', string $endDate = '2024-02-02', array $cursors = []): Plausible
    {
        return new Plausible($key, $siteId, $this->server->getURL(), '2024-01-30', $endDate, $cursors);
    }

    /**
     * The JSON body the fixture server logged after the request line.
     *
     * @return array<string, mixed>
     */
    private function query(string $request): array
    {
        /** @var array<string, mixed> */
        return \json_decode(\strstr($request, '{') ?: '', true);
    }

    /**
     * Rows are copied as they arrive: the cache empties them afterwards.
     *
     * @param array<string> $resources
     * @return array<string, array<string, array<array<string, mixed>>>>
     */
    private function export(Plausible $source, array $resources): array
    {
        $cache = new Cache();
        $source->registerCache($cache);

        $exported = [];
        $source->run($resources, function (array $breakdowns) use (&$exported) {
            foreach ($breakdowns as $breakdown) {
                /** @var Breakdown $breakdown */
                $exported[$breakdown->getName()][$breakdown->getDate()] = $breakdown->getRows();
            }
        });

        return $exported;
    }
}
